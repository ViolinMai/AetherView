use super::messages::{
    ActiveContentType, DocumentLayoutMode, EditorTab, Message, NavLocation, SidebarTab,
};
use super::AetherApp;
use crate::widgets::image_viewport::compute_image_placement;
use aether_archive::CbzDocument;
use aether_core::{natural_cmp, AppMode, OcrLanguageMode, ReadingDirection, ZoomMode};
use aether_editing::{EditOperation, NonDestructivePipeline};
use aether_image::{DetectedFormat, FormatRegistry};
use aether_ocr::OcrEngine;
use aether_pdf::PdfDocumentHandle;
use aether_platform::{
    open_directory_dialog, open_file_dialog, save_file_dialog, PlatformDiagnostics,
    WaylandDndEvent,
};
use iced::{Point, Rectangle, Size, Task};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;

impl AetherApp {
    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            // File & Folder Operations
            Message::RequestOpenFiles => Task::perform(open_file_dialog(), Message::FilesSelected),
            Message::RequestOpenDirectory => {
                Task::perform(open_directory_dialog(), Message::DirectorySelected)
            }
            Message::FilesSelected(Some(paths)) => {
                if let Some(first) = paths.first().cloned() {
                    if paths.len() > 1 {
                        self.directory_files = paths;
                        self.current_index = 0;
                    } else {
                        self.directory_files.clear();
                    }
                    return self.load_path_command(first);
                }
                Task::none()
            }
            Message::FilesSelected(None) | Message::DirectorySelected(None) => Task::none(),
            Message::DirectorySelected(Some(dir)) => self.open_directory(&dir),

            // Unified Folder Library, Home Hub & Chapter Navigation
            Message::GoHome => {
                self.push_nav_history();
                self.trigger_slide_transition(-180.0, 0.0);
                self.go_home()
            }
            Message::RefreshHomeLibrary => {
                self.reload_find_sync_and_catalog();
                self.home_series_covers.clear();
                self.home_inflight_covers.clear();
                self.home_chapter_covers.clear();
                self.home_inflight_chapter_covers.clear();
                self.schedule_home_tracked_covers()
            }
            Message::SetLibrarySection(section) => {
                self.context_menu = None;
                if self.library_section != section {
                    let dir = if Self::library_section_order(section)
                        > Self::library_section_order(self.library_section)
                    {
                        150.0
                    } else {
                        -150.0
                    };
                    self.push_nav_history();
                    self.trigger_slide_transition(dir, 0.0);
                    self.library_section = section;
                    self.home_selected_root = None;
                    self.home_tab = super::messages::HomeTab::ReadingNow;
                    self.home_series_covers.clear();
                    self.home_series_covers.shrink_to_fit();
                    self.home_inflight_covers.clear();
                    self.home_chapter_covers.clear();
                    self.home_chapter_covers.shrink_to_fit();
                    self.home_inflight_chapter_covers.clear();
                    self.refresh_home_catalog();
                }
                if self.content_type == ActiveContentType::Library {
                    return self.go_home();
                }
                self.schedule_home_tracked_covers()
            }
            Message::SetHomeTab(tab) => {
                self.context_menu = None;
                let was_library = self.content_type == ActiveContentType::Library;
                let prev_tab = self.home_tab;
                if self.content_type != ActiveContentType::None || self.home_tab != tab {
                    self.push_nav_history();
                    if was_library {
                        self.trigger_slide_transition(-180.0, 0.0);
                    } else if prev_tab != tab {
                        let dy = if Self::home_tab_order(tab) > Self::home_tab_order(prev_tab) {
                            110.0
                        } else {
                            -110.0
                        };
                        self.trigger_slide_transition(0.0, dy);
                    }
                }
                self.home_tab = tab;
                if tab == super::messages::HomeTab::AllManga {
                    self.home_selected_root = None;
                }
                if was_library {
                    return self.go_home();
                }
                if matches!(
                    tab,
                    super::messages::HomeTab::History | super::messages::HomeTab::Favorites
                ) {
                    return self.schedule_home_tracked_covers();
                }
                if tab == super::messages::HomeTab::Archive {
                    self.mummified_store = aether_core::MummifiedStore::load();
                    return self.schedule_mummified_covers();
                }
                Task::none()
            }
            Message::SelectMangaRoot(root_opt) => {
                self.context_menu = None;
                let was_library = self.content_type == ActiveContentType::Library;
                let prev_tab = self.home_tab;
                let prev_root = self.home_selected_root.clone();
                if self.content_type != ActiveContentType::None
                    || prev_tab != super::messages::HomeTab::AllManga
                    || prev_root != root_opt
                {
                    self.push_nav_history();
                    if was_library {
                        self.trigger_slide_transition(-180.0, 0.0);
                    } else if prev_tab != super::messages::HomeTab::AllManga {
                        let dy = if Self::home_tab_order(super::messages::HomeTab::AllManga)
                            > Self::home_tab_order(prev_tab)
                        {
                            110.0
                        } else {
                            -110.0
                        };
                        self.trigger_slide_transition(0.0, dy);
                    } else {
                        let roots = self.active_section_roots();
                        let slot = |r: &Option<PathBuf>| -> usize {
                            r.as_ref()
                                .and_then(|p| roots.iter().position(|x| x == p))
                                .map(|i| i + 1)
                                .unwrap_or(0)
                        };
                        let dy = if slot(&root_opt) >= slot(&prev_root) {
                            110.0
                        } else {
                            -110.0
                        };
                        self.trigger_slide_transition(0.0, dy);
                    }
                }
                self.home_selected_root = root_opt;
                self.home_tab = super::messages::HomeTab::AllManga;
                if was_library {
                    return self.go_home();
                }
                Task::none()
            }
            Message::HistorySearchChanged(q) => {
                self.history_search_query = q;
                self.history_page = 0;
                self.schedule_home_tracked_covers()
            }
            Message::HistoryPageChanged(page) => {
                self.history_page = page;
                self.schedule_home_tracked_covers()
            }
            Message::HistoryFilterWorkChanged(work) => {
                self.history_filter_work = work.filter(|s| !s.is_empty());
                self.history_filter_volume = None;
                self.history_page = 0;
                self.schedule_home_tracked_covers()
            }
            Message::HistoryFilterVolumeChanged(vol) => {
                self.history_filter_volume = vol.filter(|s| !s.is_empty());
                self.history_page = 0;
                self.schedule_home_tracked_covers()
            }
            Message::HistoryFilterNumberChanged(num) => {
                self.history_filter_number = num;
                self.history_page = 0;
                self.schedule_home_tracked_covers()
            }
            Message::HistoryClearFilters => {
                self.history_search_query.clear();
                self.history_filter_work = None;
                self.history_filter_volume = None;
                self.history_filter_number.clear();
                self.history_page = 0;
                self.schedule_home_tracked_covers()
            }
            Message::ToggleHistorySelectMode => {
                self.history_select_mode = !self.history_select_mode;
                if !self.history_select_mode {
                    self.history_selected.clear();
                }
                Task::none()
            }
            Message::HistoryToggleSelectItem(fk, ck) => {
                let key = (fk, ck);
                if !self.history_selected.remove(&key) {
                    self.history_selected.insert(key);
                }
                Task::none()
            }
            Message::HistorySelectAllVisible => {
                let entries = self.filtered_history_entries();
                let start = self.history_page.saturating_mul(50).min(entries.len());
                let end = (start + 50).min(entries.len());
                for e in &entries[start..end] {
                    self.history_selected
                        .insert((e.folder_key.clone(), e.chapter_key.clone()));
                }
                Task::none()
            }
            Message::HistoryClearSelection => {
                self.history_selected.clear();
                Task::none()
            }
            Message::HistoryFilterBySelectedWork => {
                if let Some((fk, ck)) = self.history_selected.iter().next() {
                    if let Some(entry) = self
                        .tracker
                        .history
                        .iter()
                        .find(|h| &h.folder_key == fk && &h.chapter_key == ck)
                    {
                        self.history_filter_work = Some(entry.folder_name.clone());
                        self.history_filter_volume = None;
                        self.history_page = 0;
                        return self.schedule_home_tracked_covers();
                    }
                }
                Task::none()
            }
            Message::HistoryDeleteSelected => {
                let keys: Vec<(String, String)> = self.history_selected.iter().cloned().collect();
                let removed = self.tracker.remove_history_entries(&keys);
                self.history_selected.clear();
                if removed > 0 && !self.anonymous_mode {
                    let _ = self.tracker.save();
                }
                self.status_message = format!("Removed {removed} history item(s).");
                self.schedule_home_tracked_covers()
            }
            Message::HistoryMarkSelectedRead(completed) => {
                let keys: Vec<(String, String)> = self.history_selected.iter().cloned().collect();
                let ts = aether_core::tracking::current_unix_secs();
                for (fk, ck) in &keys {
                    let folder_path = PathBuf::from(fk);
                    let ch_path = folder_path.join(ck);
                    self.tracker.ensure_tracked_folder(&folder_path);
                    let (pg, tot) = if let Some(folder) = self.tracker.folders.get_mut(fk) {
                        let ch = folder.chapters.entry(ck.clone()).or_default();
                        ch.completed = completed;
                        if completed && ch.total_pages > 0 {
                            ch.page = ch.total_pages.saturating_sub(1);
                        } else if !completed {
                            ch.page = 0;
                            ch.total_pages = 0;
                            if folder.last_chapter_key.as_deref() == Some(ck.as_str()) {
                                folder.last_chapter_key = None;
                                folder.last_chapter_title = None;
                                folder.last_page = 0;
                                folder.last_total_pages = 0;
                            }
                        }
                        ch.updated_at = ts;
                        (ch.page, ch.total_pages)
                    } else {
                        (0, 0)
                    };
                    if let Some(h) = self
                        .tracker
                        .history
                        .iter_mut()
                        .find(|h| &h.folder_key == fk && &h.chapter_key == ck)
                    {
                        h.completed = completed;
                        if !completed {
                            h.page = 0;
                        }
                    }
                    if !completed {
                        self.config
                            .document_bookmarks
                            .remove(&ch_path.to_string_lossy().to_string());
                    }
                    if !self.anonymous_mode {
                        aether_core::sync_chapter_progress_to_find(&ch_path, pg, tot, completed, ts);
                    }
                }
                if !self.anonymous_mode {
                    let _ = self.tracker.save();
                    let _ = self.config.save();
                }
                self.history_selected.clear();
                self.refresh_home_catalog();
                self.schedule_home_tracked_covers()
            }
            Message::ExportHistoryRequested => Task::perform(
                save_file_dialog("aetherview_history.json".to_string(), vec!["json"]),
                Message::ExportHistoryDestination,
            ),
            Message::ExportHistoryDestination(Some(path)) => {
                match self.tracker.export_history_json() {
                    Ok(json) => match fs::write(&path, json) {
                        Ok(()) => {
                            let msg = format!(
                                "Exported {} history entries to {}",
                                self.tracker.history.len(),
                                path.file_name()
                                    .map(|s| s.to_string_lossy().to_string())
                                    .unwrap_or_default()
                            );
                            self.history_io_status = Some(msg.clone());
                            self.status_message = msg;
                        }
                        Err(e) => {
                            self.history_io_status = Some(format!("Export failed: {e}"));
                        }
                    },
                    Err(e) => {
                        self.history_io_status = Some(format!("Export failed: {e}"));
                    }
                }
                Task::none()
            }
            Message::ExportHistoryDestination(None) => Task::none(),
            Message::ImportHistoryRequested => Task::perform(
                async move {
                    open_file_dialog()
                        .await
                        .and_then(|v| v.into_iter().next())
                },
                Message::ImportHistorySelected,
            ),
            Message::ImportHistorySelected(Some(path)) => {
                match fs::read_to_string(&path) {
                    Ok(raw) => match self.tracker.import_history_json(&raw) {
                        Ok((parsed, changed)) => {
                            if !self.anonymous_mode {
                                let _ = self.tracker.save();
                            }
                            let msg = format!(
                                "Imported {parsed} entries ({changed} added/updated)."
                            );
                            self.history_io_status = Some(msg.clone());
                            self.status_message = msg;
                            self.history_page = 0;
                            self.refresh_home_catalog();
                            return self.schedule_home_tracked_covers();
                        }
                        Err(e) => {
                            self.history_io_status = Some(format!("Import failed: {e}"));
                        }
                    },
                    Err(e) => {
                        self.history_io_status = Some(format!("Could not read file: {e}"));
                    }
                }
                Task::none()
            }
            Message::ImportHistorySelected(None) => Task::none(),
            Message::SetEndlessReading(enabled) => {
                self.config.endless_reading = enabled;
                let _ = self.config.save();
                if !enabled {
                    self.endless_next = None;
                    self.endless_next_loading_idx = None;
                } else if self.is_desktop_endless_active() {
                    return self.schedule_visible_doc_pages();
                }
                Task::none()
            }
            Message::EndlessNextChapterReady { for_doc_id, next } => {
                if for_doc_id != self.doc_id || !self.is_desktop_endless_active() {
                    return Task::none();
                }
                self.endless_next_loading_idx = None;
                if let Some(n) = next {
                    self.endless_next = Some(n);
                }
                Task::none()
            }
            Message::SetArchiveSubTab(sub) => {
                self.archive_sub_tab = sub;
                if sub == super::messages::ArchiveSubTab::Mummified {
                    self.mummified_store = aether_core::MummifiedStore::load();
                    return self.schedule_mummified_covers();
                }
                Task::none()
            }
            Message::MummifyCurrentChapter => {
                if self.mummify_in_progress {
                    return Task::none();
                }
                let Some(path) = self.current_doc_path() else {
                    return Task::none();
                };
                let series_name = self
                    .library_root
                    .as_deref()
                    .or_else(|| path.parent())
                    .and_then(|p| p.file_name())
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or_else(|| "Standalone".into());
                let chapter_title = self
                    .current_chapter_entry()
                    .map(|e| e.title.clone())
                    .or_else(|| {
                        path.file_stem()
                            .map(|s| s.to_string_lossy().to_string())
                    })
                    .unwrap_or_else(|| "Chapter".into());
                let format = if path.is_dir() {
                    "images"
                } else if self.content_type == ActiveContentType::Cbz {
                    "cbz"
                } else if path
                    .extension()
                    .and_then(|e| e.to_str())
                    .map(|s| s.eq_ignore_ascii_case("epub"))
                    .unwrap_or(false)
                {
                    "epub"
                } else {
                    "pdf"
                }
                .to_string();
                let page_count = self.current_doc_page_count();
                let img_eng = self.image_engine.clone();
                let kind = super::library::library_item_kind_for_path(&path);
                self.mummify_in_progress = true;
                self.mummify_status = Some("Mummifying...".into());

                Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || {
                            let thumb_jpeg = kind.and_then(|k| {
                                let (w, h, raw) = super::library::decode_library_cover_cached(
                                    &path, k, &img_eng,
                                )?;
                                let img = image::RgbaImage::from_raw(w, h, raw.to_vec())?;
                                let rgb = image::DynamicImage::ImageRgba8(img).to_rgb8();
                                let mut buf = Vec::new();
                                let mut enc =
                                    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut buf, 80);
                                enc.encode_image(&rgb).ok()?;
                                Some(buf)
                            });
                            aether_core::MummifiedStore::mummify_chapter(
                                &path,
                                &series_name,
                                &chapter_title,
                                &format,
                                page_count,
                                thumb_jpeg.as_deref(),
                            )
                            .map_err(|e| e.to_string())
                        })
                        .await
                        .map_err(|e| e.to_string())?
                    },
                    Message::MummifyFinished,
                )
            }
            Message::MummifyFinished(res) => {
                self.mummify_in_progress = false;
                match res {
                    Ok(ch) => {
                        self.mummified_store = aether_core::MummifiedStore::load();
                        let msg = format!("Mummified \"{}\"", ch.chapter_title);
                        self.mummify_status = Some(msg.clone());
                        self.status_message = msg;
                        return self.schedule_mummified_covers();
                    }
                    Err(e) => {
                        self.mummify_status = Some(format!("Mummify failed: {e}"));
                        self.error_banner = Some(format!("Mummify failed: {e}"));
                    }
                }
                Task::none()
            }
            Message::OpenMummifiedChapter(id) => {
                if let Some(ch) = self.mummified_store.find_by_id(&id).cloned() {
                    let stored = PathBuf::from(&ch.stored_path);
                    if stored.exists() {
                        self.push_nav_history();
                        self.trigger_slide_transition(180.0, 0.0);
                        return self.load_path_command(stored);
                    }
                    self.error_banner = Some("Mummified file missing on disk.".into());
                }
                Task::none()
            }
            Message::DeleteMummifiedChapter(id) => {
                match self.mummified_store.remove_mummified(&id) {
                    Ok(_) => {
                        self.mummified_covers.remove(&id);
                        self.status_message = "Deleted mummified chapter.".into();
                    }
                    Err(e) => {
                        self.error_banner = Some(format!("Failed to delete mummified chapter: {e}"));
                    }
                }
                Task::none()
            }
            Message::MummifiedCoverReady {
                id,
                width,
                height,
                rgba,
            } => {
                self.mummified_inflight_covers.remove(&id);
                let handle = iced::widget::image::Handle::from_rgba(width, height, rgba);
                self.mummified_covers.insert(id, (width, height, handle));
                Task::none()
            }
            Message::MummifiedCoverFailed(id) => {
                self.mummified_inflight_covers.remove(&id);
                Task::none()
            }
            Message::SetHomeCatalogFilter(filter) => {
                self.home_catalog_filter = filter;
                Task::none()
            }
            Message::ToggleHomeSidebar => {
                self.home_sidebar_collapsed = !self.home_sidebar_collapsed;
                self.last_scheduled_lib_range = None;
                Task::none()
            }
            Message::ToggleHomePinnedExpanded => {
                self.home_pinned_expanded = !self.home_pinned_expanded;
                Task::none()
            }
            Message::ToggleHomeLibrariesExpanded => {
                self.home_libraries_expanded = !self.home_libraries_expanded;
                Task::none()
            }
            Message::HomeSearchChanged(q) => {
                self.home_search_query = q;
                Task::none()
            }
            Message::TogglePinFolder(folder_path) => {
                self.context_menu = None;
                self.tracker.toggle_pin_folder(&folder_path);
                if !self.anonymous_mode {
                    let _ = self.tracker.save();
                }
                self.refresh_home_catalog();
                self.schedule_home_tracked_covers()
            }
            Message::ToggleArchiveFolder(folder_path) => {
                self.context_menu = None;
                let canon = fs::canonicalize(&folder_path).unwrap_or(folder_path);
                let before = self.config.archived_folders.len();
                self.config.archived_folders.retain(|p| {
                    fs::canonicalize(p).unwrap_or_else(|_| p.clone()) != canon
                });
                if self.config.archived_folders.len() == before {
                    self.config.archived_folders.push(canon);
                    self.status_message = "Series archived.".into();
                } else {
                    self.status_message = "Series restored from archive.".into();
                }
                let _ = self.config.save();
                self.refresh_home_catalog();
                self.schedule_home_tracked_covers()
            }
            Message::UnhidePath(path) => {
                aether_core::set_find_hidden(&path, false);
                let canon = fs::canonicalize(&path)
                    .unwrap_or_else(|_| path.clone())
                    .to_string_lossy()
                    .to_string();
                self.find_hidden.remove(&canon);
                self.find_hidden.remove(&path.to_string_lossy().to_string());
                self.refresh_home_catalog();
                self.schedule_home_tracked_covers()
            }
            Message::UnhideAllPaths => {
                let all: Vec<PathBuf> = self.find_hidden.iter().map(PathBuf::from).collect();
                for p in all {
                    aether_core::set_find_hidden(&p, false);
                }
                self.find_hidden.clear();
                self.refresh_home_catalog();
                self.schedule_home_tracked_covers()
            }
            Message::SetSyncHomeBgToWeb(enabled) => {
                self.config.sync_home_bg_to_web = enabled;
                let _ = self.config.save();
                Task::none()
            }
            Message::BackgroundSyncTick => {
                let trk_m = fs::metadata(aether_core::LibraryTracker::storage_path())
                    .and_then(|m| m.modified())
                    .ok()
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .map(|d| d.as_millis() as u64)
                    .unwrap_or(0);
                let find_m = aether_core::find_progress_file()
                    .and_then(|p| fs::metadata(p).ok())
                    .and_then(|m| m.modified().ok())
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .map(|d| d.as_millis() as u64)
                    .unwrap_or(0);
                let mum_m = fs::metadata(aether_core::MummifiedStore::index_path())
                    .and_then(|m| m.modified())
                    .ok()
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .map(|d| d.as_millis() as u64)
                    .unwrap_or(0);
                if (trk_m, find_m, mum_m) != self.last_sync_mtimes {
                    let was_init = self.last_sync_mtimes != (0, 0, 0);
                    self.last_sync_mtimes = (trk_m, find_m, mum_m);
                    if was_init {
                        self.tracker = aether_core::LibraryTracker::load();
                        self.mummified_store = aether_core::MummifiedStore::load();
                        self.reload_find_sync_and_catalog();
                        let t_home = self.schedule_home_tracked_covers();
                        let t_mum = self.schedule_mummified_covers();
                        if self.content_type == ActiveContentType::Library {
                            self.refresh_library_progress();
                            self.last_scheduled_lib_range = None;
                            let t_lib = self.schedule_library_covers_for_visible();
                            return Task::batch([t_home, t_mum, t_lib]);
                        }
                        return Task::batch([t_home, t_mum]);
                    }
                }
                Task::none()
            }
            Message::AddMangaRootFolder => {
                Task::perform(open_directory_dialog(), Message::MangaRootFolderSelected)
            }
            Message::MangaRootFolderSelected(Some(dir)) => {
                let canon = fs::canonicalize(&dir).unwrap_or(dir);
                if canon.is_dir() && !self.config.manga_root_folders.contains(&canon) {
                    self.config.manga_root_folders.push(canon.clone());
                    let _ = self.config.save();
                }
                if canon.is_dir() {
                    aether_core::add_library_root_to_find_config(&canon, "manga");
                }
                self.reload_find_sync_and_catalog();
                self.schedule_home_tracked_covers()
            }
            Message::MangaRootFolderSelected(None) => Task::none(),
            Message::RemoveMangaRootFolder(dir) => {
                let canon = fs::canonicalize(&dir).unwrap_or_else(|_| dir.clone());
                self.config.manga_root_folders.retain(|p| {
                    p != &dir && fs::canonicalize(p).unwrap_or_else(|_| p.clone()) != canon
                });
                let _ = self.config.save();
                aether_core::remove_library_root_from_find_config(&canon, "manga");
                self.reload_find_sync_and_catalog();
                Task::none()
            }
            Message::AddMangaWork => {
                Task::perform(open_directory_dialog(), Message::MangaWorkSelected)
            }
            Message::MangaWorkSelected(Some(dir)) => {
                let canon = fs::canonicalize(&dir).unwrap_or(dir);
                if canon.is_dir() && !self.config.manga_work_folders.contains(&canon) {
                    self.config.manga_work_folders.push(canon.clone());
                    let _ = self.config.save();
                }
                if canon.is_dir() && !self.anonymous_mode {
                    self.tracker.ensure_tracked_folder(&canon);
                    let _ = self.tracker.save();
                }
                self.library_section = super::messages::LibrarySection::Manga;
                self.reload_find_sync_and_catalog();
                self.schedule_home_tracked_covers()
            }
            Message::MangaWorkSelected(None) => Task::none(),
            Message::RemoveMangaWork(dir) => {
                let canon = fs::canonicalize(&dir).unwrap_or_else(|_| dir.clone());
                self.config.manga_work_folders.retain(|p| {
                    p != &dir && fs::canonicalize(p).unwrap_or_else(|_| p.clone()) != canon
                });
                let _ = self.config.save();
                self.refresh_home_catalog();
                Task::none()
            }
            Message::AddNovelRootFolder => {
                Task::perform(open_directory_dialog(), Message::NovelRootFolderSelected)
            }
            Message::NovelRootFolderSelected(Some(dir)) => {
                let canon = fs::canonicalize(&dir).unwrap_or(dir);
                if canon.is_dir() && !self.config.novel_root_folders.contains(&canon) {
                    self.config.novel_root_folders.push(canon.clone());
                    let _ = self.config.save();
                }
                if canon.is_dir() {
                    aether_core::add_library_root_to_find_config(&canon, "novels");
                }
                self.library_section = super::messages::LibrarySection::Novels;
                self.reload_find_sync_and_catalog();
                self.schedule_home_tracked_covers()
            }
            Message::NovelRootFolderSelected(None) => Task::none(),
            Message::RemoveNovelRootFolder(dir) => {
                let canon = fs::canonicalize(&dir).unwrap_or_else(|_| dir.clone());
                self.config.novel_root_folders.retain(|p| {
                    p != &dir && fs::canonicalize(p).unwrap_or_else(|_| p.clone()) != canon
                });
                let _ = self.config.save();
                aether_core::remove_library_root_from_find_config(&canon, "novels");
                self.reload_find_sync_and_catalog();
                Task::none()
            }
            Message::AddNovelWork => {
                Task::perform(open_directory_dialog(), Message::NovelWorkSelected)
            }
            Message::NovelWorkSelected(Some(dir)) => {
                let canon = fs::canonicalize(&dir).unwrap_or(dir);
                if canon.is_dir() && !self.config.novel_work_folders.contains(&canon) {
                    self.config.novel_work_folders.push(canon.clone());
                    let _ = self.config.save();
                }
                if canon.is_dir() && !self.anonymous_mode {
                    self.tracker.ensure_tracked_folder(&canon);
                    let _ = self.tracker.save();
                }
                self.library_section = super::messages::LibrarySection::Novels;
                self.reload_find_sync_and_catalog();
                self.schedule_home_tracked_covers()
            }
            Message::NovelWorkSelected(None) => Task::none(),
            Message::RemoveNovelWork(dir) => {
                let canon = fs::canonicalize(&dir).unwrap_or_else(|_| dir.clone());
                self.config.novel_work_folders.retain(|p| {
                    p != &dir && fs::canonicalize(p).unwrap_or_else(|_| p.clone()) != canon
                });
                let _ = self.config.save();
                self.refresh_home_catalog();
                Task::none()
            }
            Message::StartNovelDarkModeConvert(path) => {
                self.context_menu = None;
                if self.dark_mode_job.is_some() {
                    self.status_message = "Another Dark Mode conversion is already running.".into();
                    return Task::none();
                }
                let title = path
                    .file_stem()
                    .or_else(|| path.file_name())
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or_else(|| "Novel".into());
                let done_pages = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
                let total_pages = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
                let cancel = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
                self.dark_mode_job = Some(super::dark_mode_jobs::DarkModeJobProgress {
                    file_path: path.clone(),
                    title,
                    done_pages: done_pages.clone(),
                    total_pages: total_pages.clone(),
                    cancel: cancel.clone(),
                });
                let job_path = path.clone();
                Task::perform(
                    async move {
                        let p2 = job_path.clone();
                        tokio::task::spawn_blocking(move || {
                            super::dark_mode_jobs::convert_file_to_dark_mode(
                                &p2,
                                done_pages,
                                total_pages,
                                cancel,
                            )
                        })
                        .await
                        .unwrap_or_else(|e| Err(e.to_string()))
                    },
                    move |result| Message::NovelDarkModeFinished {
                        path: path.clone(),
                        result,
                    },
                )
            }
            Message::CancelNovelDarkModeConvert => {
                if let Some(job) = &self.dark_mode_job {
                    job.cancel.store(true, Ordering::Relaxed);
                }
                self.status_message = "Cancelling Dark Mode conversion...".into();
                Task::none()
            }
            Message::NovelDarkModeFinished { path, result } => {
                self.dark_mode_job = None;
                match result {
                    Ok(()) => {
                        let key = aether_image::ImageCacheSystem::compute_file_key(&path);
                        let _ = self.image_engine.cache.remove_disk_thumbnail(&key);
                        self.library_covers.pop(&path);
                        self.home_chapter_covers.remove(&path);
                        self.home_series_covers.clear();
                        self.last_scheduled_lib_range = None;
                        self.status_message =
                            "Dark Mode created (3-day light-mode backup saved).".into();
                        let is_open_here = self
                            .pdf_doc
                            .as_ref()
                            .map(|d| d.path == path)
                            .unwrap_or(false)
                            || self
                                .cbz_doc
                                .as_ref()
                                .map(|d| d.archive_path == path)
                                .unwrap_or(false);
                        if is_open_here {
                            return self.load_path_command(path);
                        }
                        if self.content_type == ActiveContentType::Library {
                            return self.schedule_library_covers_for_visible();
                        }
                        return self.schedule_home_tracked_covers();
                    }
                    Err(e) => {
                        self.error_banner = Some(format!("Dark Mode: {}", e));
                    }
                }
                Task::none()
            }
            Message::RestoreNovelLightMode(path) => {
                self.context_menu = None;
                match super::dark_mode_jobs::restore_light_mode_backup(&path) {
                    Ok(()) => {
                        let key = aether_image::ImageCacheSystem::compute_file_key(&path);
                        let _ = self.image_engine.cache.remove_disk_thumbnail(&key);
                        self.library_covers.pop(&path);
                        self.home_chapter_covers.remove(&path);
                        self.home_series_covers.clear();
                        self.last_scheduled_lib_range = None;
                        self.status_message = "Restored original Light Mode file.".into();
                        let is_open_here = self
                            .pdf_doc
                            .as_ref()
                            .map(|d| d.path == path)
                            .unwrap_or(false)
                            || self
                                .cbz_doc
                                .as_ref()
                                .map(|d| d.archive_path == path)
                                .unwrap_or(false);
                        if is_open_here {
                            return self.load_path_command(path);
                        }
                        if self.content_type == ActiveContentType::Library {
                            return self.schedule_library_covers_for_visible();
                        }
                        return self.schedule_home_tracked_covers();
                    }
                    Err(e) => {
                        self.error_banner = Some(e);
                    }
                }
                Task::none()
            }
            Message::StartMigrateRoot(old_root) => Task::perform(
                open_directory_dialog(),
                move |new_root| Message::MigrateRootDestinationSelected {
                    old_root: old_root.clone(),
                    new_root,
                },
            ),
            Message::MigrateRootDestinationSelected {
                old_root,
                new_root: Some(new_root),
            } => {
                match aether_core::migrate_root_progress(
                    &old_root,
                    &new_root,
                    &mut self.config,
                    &mut self.tracker,
                ) {
                    Ok(report) => {
                        self.migration_status = Some(format!(
                            "Migrated {} folder(s), {} chapter(s), {} history item(s), {} Find entry(s). Backups saved.",
                            report.remapped_folders,
                            report.remapped_chapters,
                            report.remapped_history,
                            report.remapped_find_entries
                        ));
                        self.home_series_covers.clear();
                        self.home_chapter_covers.clear();
                        self.reload_find_sync_and_catalog();
                        return self.schedule_home_tracked_covers();
                    }
                    Err(e) => {
                        self.migration_status = Some(format!("Migration failed: {}", e));
                    }
                }
                Task::none()
            }
            Message::MigrateRootDestinationSelected { new_root: None, .. } => Task::none(),
            Message::ToggleDocDarkMode => {
                self.doc_dark_mode = !self.doc_dark_mode;
                self.status_message = if self.doc_dark_mode {
                    "Smart Dark Mode ON (illustrations preserved)".into()
                } else {
                    "Smart Dark Mode OFF".into()
                };
                match self.content_type {
                    ActiveContentType::Pdf | ActiveContentType::Cbz => {
                        self.doc_page_textures.clear();
                        self.doc_inflight_pages.clear();
                        self.gpu_manager.clear_document_textures();
                        return self.schedule_visible_doc_pages();
                    }
                    ActiveContentType::Image => {
                        if let Some(base) = &self.base_frame {
                            if self.doc_dark_mode {
                                let mut frame = base.clone();
                                let mut buf = frame.rgba_pixels.to_vec();
                                aether_image::apply_novel_dark_mode_rgba(
                                    &mut buf,
                                    frame.width,
                                    frame.height,
                                    &aether_image::DarkModeConfig::default(),
                                );
                                frame.rgba_pixels = bytes::Bytes::from(buf);
                                let surface = aether_gpu::GpuResourceManager::from_rgba_bytes(
                                    frame.width,
                                    frame.height,
                                    frame.rgba_pixels.clone(),
                                );
                                self.active_surface = Some(surface);
                                self.active_frame = Some(frame);
                            } else {
                                self.active_surface = self.base_surface.clone();
                                self.active_frame = Some(base.clone());
                            }
                        }
                    }
                    _ => {}
                }
                Task::none()
            }
            Message::SetNovelAutoDarkMode(enabled) => {
                self.config.novel_auto_dark_mode = enabled;
                let _ = self.config.save();
                Task::none()
            }
            Message::OpenChapterDirect {
                folder_path,
                chapter_path,
            } => {
                if !chapter_path.exists() {
                    self.error_banner =
                        Some(format!("Chapter not found: {}", chapter_path.display()));
                    return Task::none();
                }
                self.push_nav_history();
                self.trigger_slide_transition(180.0, 0.0);
                if folder_path.is_dir() {
                    let _ = self.open_library_folder(&folder_path);
                }
                self.load_path_command(chapter_path)
            }
            Message::HomeChapterCoverReady {
                path,
                width,
                height,
                rgba,
            } => {
                self.home_inflight_chapter_covers.remove(&path);
                let handle = iced::widget::image::Handle::from_rgba(width, height, rgba);
                self.home_chapter_covers.insert(path, (width, height, handle));
                Task::none()
            }
            Message::HomeChapterCoverFailed(path) => {
                self.home_inflight_chapter_covers.remove(&path);
                Task::none()
            }
            Message::OpenTrackedSeries {
                folder_path,
                resume_directly,
            } => {
                if !folder_path.is_dir() {
                    self.error_banner = Some(format!("Folder not found: {}", folder_path.display()));
                    return Task::none();
                }
                self.push_nav_history();
                self.trigger_slide_transition(180.0, 0.0);
                let open_task = self.open_library_folder(&folder_path);
                if resume_directly {
                    let resume_task = self.resume_reading();
                    return Task::batch(vec![open_task, resume_task]);
                }
                open_task
            }
            Message::UntrackFolderPath(folder_path) => {
                let key = aether_core::LibraryTracker::canonical_folder_key(&folder_path);
                if self.tracker.is_folder_tracked(&folder_path) {
                    self.tracker.toggle_track_folder(&folder_path);
                    let _ = self.tracker.save();
                }
                self.home_series_covers.remove(&key);
                self.home_inflight_covers.remove(&key);
                self.refresh_home_catalog();
                Task::none()
            }
            Message::HomeSeriesCoverReady {
                folder_key,
                width,
                height,
                rgba,
            } => {
                self.home_inflight_covers.remove(&folder_key);
                let handle = iced::widget::image::Handle::from_rgba(width, height, rgba);
                self.home_series_covers
                    .insert(folder_key, (width, height, handle));
                Task::none()
            }
            Message::HomeSeriesCoverFailed(folder_key) => {
                self.home_inflight_covers.remove(&folder_key);
                Task::none()
            }
            Message::HistoryThumbSaved {
                folder_key,
                chapter_key,
                thumb_file,
            } => {
                if self.tracker.set_history_thumb(&folder_key, &chapter_key, thumb_file.clone())
                    && !self.anonymous_mode
                {
                    let _ = self.tracker.save();
                }
                if !self.history_covers.contains_key(&thumb_file)
                    && self.history_inflight_covers.insert(thumb_file.clone())
                {
                    return Task::perform(
                        async move {
                            let tf = thumb_file.clone();
                            let res = tokio::task::spawn_blocking(move || {
                                super::library::decode_history_thumb_file(&tf)
                            })
                            .await
                            .ok()
                            .flatten();
                            (thumb_file, res)
                        },
                        |(thumb_file, opt)| match opt {
                            Some((width, height, rgba)) => Message::HistoryCoverReady {
                                thumb_file,
                                width,
                                height,
                                rgba,
                            },
                            None => Message::HistoryCoverFailed(thumb_file),
                        },
                    );
                }
                Task::none()
            }
            Message::HistoryCoverReady {
                thumb_file,
                width,
                height,
                rgba,
            } => {
                self.history_inflight_covers.remove(&thumb_file);
                let handle = iced::widget::image::Handle::from_rgba(width, height, rgba);
                self.history_covers.insert(thumb_file, (width, height, handle));
                Task::none()
            }
            Message::HistoryCoverFailed(thumb_file) => {
                if !thumb_file.is_empty() {
                    self.history_inflight_covers.remove(&thumb_file);
                }
                Task::none()
            }
            Message::ReturnToLibrary => {
                self.push_nav_history();
                self.trigger_slide_transition(-180.0, 0.0);
                self.return_to_library()
            }
            Message::NavigateUpLibraryFolder => {
                self.context_menu = None;
                self.push_nav_history();
                self.trigger_slide_transition(-180.0, 0.0);
                if let Some(parent) = self.library_parent_inside_roots() {
                    self.open_library_folder(&parent)
                } else {
                    self.go_home()
                }
            }
            Message::ResumeReading => self.resume_reading(),
            Message::ToggleTrackCurrentFolder => {
                if let Some(root) = self.library_root.clone() {
                    let tracked = self.tracker.toggle_track_folder(&root);
                    if tracked {
                        self.tracker.set_folder_total_chapters(&root, self.library_items.len());
                        if matches!(self.content_type, ActiveContentType::Pdf | ActiveContentType::Cbz) {
                            self.tracker.set_folder_zoom(&root, self.doc_zoom);
                        }
                        self.record_current_reading_progress(false, true);
                        let _ = self.tracker.save();
                        self.status_message = "Series tracking enabled ★".into();
                    } else {
                        self.library_filter_mode = self.default_library_filter_mode();
                        let _ = self.tracker.save();
                        self.status_message = "Series tracking paused".into();
                    }
                    self.refresh_library_progress();
                }
                Task::none()
            }
            Message::ToggleChapterRead(idx) => {
                if let (Some(root), Some(entry)) = (
                    self.library_root.clone(),
                    self.library_items.get(idx).cloned(),
                ) {
                    let completed = self.tracker.toggle_chapter_completed(&root, &entry.path);
                    if !self.anonymous_mode {
                        let _ = self.tracker.save();
                        if let Some(ch) = self.tracker.chapter_progress(&root, &entry.path) {
                            aether_core::sync_chapter_progress_to_find(
                                &entry.path,
                                ch.page,
                                ch.total_pages,
                                ch.completed,
                                ch.updated_at,
                            );
                        }
                    }
                    if let Some(item) = self.library_items.get_mut(idx) {
                        item.completed = completed;
                    }
                    self.recompute_filtered_library_indices();
                    return self.schedule_library_covers_for_visible();
                }
                Task::none()
            }
            Message::SetLibraryFilterMode(mode) => {
                self.library_filter_mode = mode;
                self.recompute_filtered_library_indices();
                self.library_scroll_y = 0.0;
                self.library_wheel_target_y = None;
                self.schedule_library_covers_for_visible()
            }
            Message::SetDefaultGridFilter(mode) => {
                self.config.default_grid_filter = mode;
                let _ = self.config.save();
                if self.content_type == ActiveContentType::Library {
                    self.library_filter_mode = self.default_library_filter_mode();
                    self.recompute_filtered_library_indices();
                    self.library_scroll_y = 0.0;
                    self.library_wheel_target_y = None;
                    return self.schedule_library_covers_for_visible();
                }
                Task::none()
            }
            Message::ToggleBlurUnreadCurrentFolder => {
                if let Some(target) = self.blur_toggle_target_dir() {
                    let now_on = self.config.toggle_folder_blur_unread(&target);
                    let _ = self.config.save();
                    self.status_message = if now_on {
                        "Blurring unread posters for this series".into()
                    } else {
                        "Unblurred unread posters for this series".into()
                    };
                    self.last_scheduled_lib_range = None;
                    return self.schedule_library_covers_for_visible();
                }
                Task::none()
            }
            Message::OpenLibraryItem(idx) => {
                self.context_menu = None;
                self.library_select_mode = false;
                self.library_selected.clear();
                self.library_selection_anchor = None;
                self.push_nav_history();
                self.trigger_slide_transition(180.0, 0.0);
                self.open_library_index(idx)
            }
            Message::ToggleLibrarySelectMode => {
                self.context_menu = None;
                self.library_select_mode = !self.library_select_mode;
                if !self.library_select_mode {
                    self.library_selected.clear();
                    self.library_selection_anchor = None;
                }
                Task::none()
            }
            Message::LibrarySelectItem {
                entry_index,
                ctrl,
                shift,
            } => {
                self.context_menu = None;
                self.library_select_mode = true;
                if shift {
                    if let Some(anchor) = self.library_selection_anchor {
                        let filtered = self.filtered_library_indices().to_vec();
                        let a_pos = filtered.iter().position(|&i| i == anchor);
                        let b_pos = filtered.iter().position(|&i| i == entry_index);
                        if let (Some(ap), Some(bp)) = (a_pos, b_pos) {
                            let lo = ap.min(bp);
                            let hi = ap.max(bp);
                            if !ctrl && !self.library_select_mode {
                                self.library_selected.clear();
                            }
                            for &ei in &filtered[lo..=hi] {
                                self.library_selected.insert(ei);
                            }
                        } else {
                            self.library_selected.insert(entry_index);
                        }
                    } else {
                        self.library_selected.insert(entry_index);
                        self.library_selection_anchor = Some(entry_index);
                    }
                } else {
                    if !self.library_selected.remove(&entry_index) {
                        self.library_selected.insert(entry_index);
                    }
                    self.library_selection_anchor = Some(entry_index);
                }
                Task::none()
            }
            Message::LibrarySelectAll => {
                if self.content_type == ActiveContentType::Library {
                    self.library_select_mode = true;
                    self.library_selected.clear();
                    for &ei in &self.cached_filtered_library_indices {
                        self.library_selected.insert(ei);
                    }
                }
                Task::none()
            }
            Message::LibraryClearSelection => {
                self.library_selected.clear();
                self.library_selection_anchor = None;
                Task::none()
            }
            Message::OpenChapterContextMenu {
                entry_index,
                shift,
                x,
                y,
            } => {
                if self.library_select_mode {
                    if shift {
                        return self.update(Message::LibrarySelectItem {
                            entry_index,
                            ctrl: true,
                            shift: true,
                        });
                    }
                    return Task::none();
                }
                let pos = if x > 0.0 || y > 0.0 {
                    (x, y)
                } else {
                    self.last_cursor_pos
                };
                self.context_menu = Some(super::messages::ContextMenuState {
                    pos,
                    target: super::messages::ContextMenuTarget::Chapter(entry_index),
                });
                Task::none()
            }
            Message::OpenSeriesContextMenu { folder_path } => {
                self.context_menu = Some(super::messages::ContextMenuState {
                    pos: self.last_cursor_pos,
                    target: super::messages::ContextMenuTarget::Series(folder_path),
                });
                Task::none()
            }
            Message::OpenHomeChapterContextMenu {
                folder_path,
                chapter_path,
                title,
                completed,
            } => {
                self.context_menu = Some(super::messages::ContextMenuState {
                    pos: self.last_cursor_pos,
                    target: super::messages::ContextMenuTarget::HomeChapter {
                        folder_path,
                        chapter_path,
                        title,
                        completed,
                    },
                });
                Task::none()
            }
            Message::CloseContextMenu => {
                self.context_menu = None;
                Task::none()
            }
            Message::ContextMarkChapterRead {
                entry_index,
                completed,
            } => {
                self.context_menu = None;
                self.mark_chapter_indices_read(&[entry_index], completed);
                self.last_scheduled_lib_range = None;
                self.schedule_library_covers_for_visible()
            }
            Message::ContextMarkPathRead {
                folder_path,
                chapter_path,
                completed,
            } => {
                self.context_menu = None;
                if !self.anonymous_mode {
                    self.tracker.ensure_tracked_folder(&folder_path);
                    let fk = aether_core::LibraryTracker::canonical_folder_key(&folder_path);
                    let ck = aether_core::LibraryTracker::chapter_key(&chapter_path);
                    let ts = aether_core::tracking::current_unix_secs();
                    let (pg, tot) = if let Some(folder) = self.tracker.folders.get_mut(&fk) {
                        let ch = folder.chapters.entry(ck.clone()).or_default();
                        ch.completed = completed;
                        if completed && ch.total_pages > 0 {
                            ch.page = ch.total_pages.saturating_sub(1);
                        } else if !completed {
                            ch.page = 0;
                            ch.total_pages = 0;
                            if folder.last_chapter_key.as_deref() == Some(ck.as_str()) {
                                folder.last_chapter_key = None;
                                folder.last_chapter_title = None;
                                folder.last_page = 0;
                                folder.last_total_pages = 0;
                            }
                        }
                        ch.updated_at = ts;
                        (ch.page, ch.total_pages)
                    } else {
                        (0, 0)
                    };
                    if !completed {
                        self.config
                            .document_bookmarks
                            .remove(&chapter_path.to_string_lossy().to_string());
                        let _ = self.config.save();
                    }
                    if completed {
                        self.tracker.upsert_history_entry(
                            &folder_path,
                            &chapter_path,
                            pg,
                            tot,
                            true,
                            ts,
                            None,
                        );
                    }
                    let _ = self.tracker.save();
                    aether_core::sync_chapter_progress_to_find(
                        &chapter_path,
                        pg,
                        tot,
                        completed,
                        ts,
                    );
                }
                self.refresh_home_catalog();
                self.schedule_home_tracked_covers()
            }
            Message::ContextMarkSelectedRead(completed) => {
                self.context_menu = None;
                let mut indices: Vec<usize> = self.library_selected.iter().copied().collect();
                indices.sort_unstable();
                self.mark_chapter_indices_read(&indices, completed);
                self.last_scheduled_lib_range = None;
                self.schedule_library_covers_for_visible()
            }
            Message::ContextDeleteChapters(paths) => {
                self.context_menu = None;
                let mut deleted_any = false;
                let mut deleted_set = std::collections::HashSet::new();
                for p in paths {
                    match crate::server::trash_or_delete_path(&p) {
                        Ok(()) => {
                            deleted_any = true;
                            self.library_covers.pop(&p);
                            deleted_set.insert(p);
                        }
                        Err(e) => {
                            self.error_banner = Some(format!("Delete failed: {e}"));
                        }
                    }
                }
                if deleted_any {
                    self.library_items.retain(|e| !deleted_set.contains(&e.path));
                    self.library_selected.clear();
                    self.library_selection_anchor = None;
                    if let Some(root) = self.library_root.clone() {
                        if self.tracker.is_folder_tracked(&root) {
                            self.tracker.set_folder_total_chapters(&root, self.library_items.len());
                            if !self.anonymous_mode {
                                let _ = self.tracker.save();
                            }
                        }
                    }
                    self.recompute_filtered_library_indices();
                    self.refresh_home_catalog();
                }
                Task::none()
            }
            Message::ContextToggleFavorite(target_path) => {
                self.context_menu = None;
                let now_fav = aether_core::toggle_find_favorite(&target_path);
                let canon = fs::canonicalize(&target_path)
                    .unwrap_or_else(|_| target_path.clone())
                    .to_string_lossy()
                    .to_string();
                if now_fav {
                    self.find_favorites.insert(canon.clone());
                } else {
                    self.find_favorites.remove(&canon);
                }
                for item in &mut self.library_items {
                    let ic = fs::canonicalize(&item.path)
                        .unwrap_or_else(|_| item.path.clone())
                        .to_string_lossy()
                        .to_string();
                    if ic == canon {
                        item.is_favorite = now_fav;
                    }
                }
                self.refresh_home_catalog();
                self.schedule_home_tracked_covers()
            }
            Message::ContextHidePaths(paths) => {
                self.context_menu = None;
                for p in paths {
                    aether_core::set_find_hidden(&p, true);
                    let canon = fs::canonicalize(&p)
                        .unwrap_or(p)
                        .to_string_lossy()
                        .to_string();
                    self.find_hidden.insert(canon);
                }
                self.library_selected.clear();
                self.recompute_filtered_library_indices();
                self.refresh_home_catalog();
                Task::none()
            }
            Message::ContextOpenInFileManager(target_path) => {
                self.context_menu = None;
                let dir = if target_path.is_dir() {
                    target_path
                } else {
                    target_path
                        .parent()
                        .map(PathBuf::from)
                        .unwrap_or(target_path)
                };
                let _ = std::process::Command::new("xdg-open").arg(dir).spawn();
                Task::none()
            }
            Message::LibraryFilterChanged(q) => {
                self.library_filter = q;
                self.recompute_filtered_library_indices();
                self.library_scroll_y = 0.0;
                self.library_wheel_target_y = None;
                self.schedule_library_covers_for_visible()
            }
            Message::LibraryScrollWheel(delta_px) => {
                let filtered_len = self.filtered_library_indices().len();
                let max_s = self.library_grid_metrics(filtered_len).max_scroll();
                let base_y = self.library_wheel_target_y.unwrap_or(self.library_scroll_y);
                self.library_wheel_target_y = Some((base_y + delta_px * 1.15).clamp(0.0, max_s));
                self.last_ui_tick = Some(std::time::Instant::now());
                Task::none()
            }
            Message::LibraryScrollToY(y) => {
                let filtered_len = self.filtered_library_indices().len();
                let max_s = self.library_grid_metrics(filtered_len).max_scroll();
                self.library_wheel_target_y = None;
                self.library_scroll_y = y.clamp(0.0, max_s);
                self.schedule_library_covers_for_visible()
            }
            Message::LibraryViewportBounds(w, h) => {
                self.library_vp_size = (w.max(200.0), h.max(120.0));
                if let Some(target_idx) = self.library_pending_autoscroll.take() {
                    self.library_scroll_y = self.compute_library_autoscroll_y(target_idx);
                } else {
                    let filtered_len = self.filtered_library_indices().len();
                    let max_s = self.library_grid_metrics(filtered_len).max_scroll();
                    self.library_scroll_y = self.library_scroll_y.clamp(0.0, max_s);
                }
                self.schedule_library_covers_for_visible()
            }
            Message::LibraryVisibleRange { start: _, end: _ } => {
                self.schedule_library_covers_for_visible()
            }
            Message::LibraryCoverReady {
                path,
                width,
                height,
                rgba,
            } => {
                self.library_inflight_covers.remove(&path);
                let handle = iced::widget::image::Handle::from_rgba(width, height, rgba);
                self.library_covers.put(path, (width, height, handle));
                Task::none()
            }
            Message::LibraryBlurredCoverReady {
                path,
                width,
                height,
                rgba,
            } => {
                self.library_inflight_blurred.remove(&path);
                let handle = iced::widget::image::Handle::from_rgba(width, height, rgba);
                self.library_blurred_covers.put(path, (width, height, handle));
                Task::none()
            }
            Message::LibraryCoverFailed(path) => {
                self.library_inflight_covers.remove(&path);
                self.library_inflight_blurred.remove(&path);
                self.library_failed_covers.insert(path);
                self.last_scheduled_lib_range = None;
                Task::none()
            }
            Message::NextChapter => {
                if let Some(cur) = self.current_library_index {
                    if cur + 1 < self.library_items.len() {
                        // Persist zoom & mark finished chapter as READ when advancing.
                        self.save_current_doc_zoom(true);
                        self.record_current_reading_progress(true, true);
                        return self.open_library_index(cur + 1);
                    }
                }
                Task::none()
            }
            Message::PrevChapter => {
                if let Some(cur) = self.current_library_index {
                    if cur > 0 {
                        self.save_current_doc_zoom(true);
                        return self.open_library_index(cur - 1);
                    }
                }
                Task::none()
            }

            // Interactive Bottom-Left Smart Page Jump
            Message::StartPageJumpEdit => {
                let total = match self.content_type {
                    ActiveContentType::Pdf | ActiveContentType::Cbz => self.current_doc_page_count(),
                    ActiveContentType::Image => self.directory_files.len(),
                    _ => 0,
                };
                if total == 0 {
                    return Task::none();
                }
                let cur = match self.content_type {
                    ActiveContentType::Pdf | ActiveContentType::Cbz => {
                        self.current_doc_page_index() + 1
                    }
                    ActiveContentType::Image => self.current_index + 1,
                    _ => 1,
                };
                self.page_jump_editing = true;
                self.page_jump_input = cur.to_string();
                self.bottom_hud_target = 1.0;
                self.set_cursor_hidden_state(false);
                let id = self.page_jump_input_id.clone();
                Task::batch(vec![
                    iced::widget::text_input::focus(id.clone()),
                    iced::widget::text_input::select_all(id),
                ])
            }
            Message::PageJumpInputChanged(val) => {
                self.page_jump_input = val;
                Task::none()
            }
            Message::PageJumpSubmit => {
                self.page_jump_editing = false;
                let (cur, total) = match self.content_type {
                    ActiveContentType::Pdf | ActiveContentType::Cbz => (
                        self.current_doc_page_index(),
                        self.current_doc_page_count(),
                    ),
                    ActiveContentType::Image => (self.current_index, self.directory_files.len()),
                    _ => (0, 0),
                };
                if let Some(target) =
                    super::document::parse_smart_page_jump(&self.page_jump_input, cur, total)
                {
                    return self.select_index(target);
                }
                Task::none()
            }
            Message::CancelPageJumpEdit => {
                self.page_jump_editing = false;
                Task::none()
            }

            // Window, Auto-Hide Chrome, Cursor Idle & Native Wayland Drag & Drop
            Message::WindowResized(w, h) => {
                self.window_width = w.max(320.0);
                self.window_height = h.max(240.0);
                if self.content_type == ActiveContentType::Image {
                    self.clamp_current_image_pan();
                }
                Task::none()
            }
            Message::WindowUnfocused => {
                self.key_scroll_down_held = false;
                self.key_scroll_up_held = false;
                self.doc_is_scrubbing = false;
                if self.is_auto_hide_mode() {
                    self.top_bar_target = 0.0;
                }
                self.set_cursor_hidden_state(false);
                Task::none()
            }
            Message::MouseMovedOnWindow(x, y) => {
                let moved = (x - self.last_cursor_pos.0).abs() > 1.2
                    || (y - self.last_cursor_pos.1).abs() > 1.2;
                self.last_cursor_pos = (x, y);
                self.update_top_bar_hover(x, y);
                if moved {
                    self.wake_bottom_hud_and_cursor();
                }
                Task::none()
            }
            Message::KeyScrollDown(pressed) => {
                if pressed {
                    if !self.key_scroll_down_held {
                        self.key_scroll_down_held = true;
                        self.doc_wheel_target_y = None;
                        self.hide_hud_and_cursor_for_reading();
                        self.last_ui_tick = Some(std::time::Instant::now());
                    }
                } else {
                    self.key_scroll_down_held = false;
                }
                Task::none()
            }
            Message::KeyScrollUp(pressed) => {
                if pressed {
                    if !self.key_scroll_up_held {
                        self.key_scroll_up_held = true;
                        self.doc_wheel_target_y = None;
                        self.hide_hud_and_cursor_for_reading();
                        self.last_ui_tick = Some(std::time::Instant::now());
                    }
                } else {
                    self.key_scroll_up_held = false;
                }
                Task::none()
            }
            Message::CheckIdleTimeout => {
                if self.is_auto_hide_mode()
                    && !self.page_jump_editing
                    && self.last_mouse_activity.elapsed().as_secs_f32() >= 1.0
                {
                    let (cx, cy) = self.last_cursor_pos;
                    if !self.is_cursor_over_chrome(cx, cy) {
                        self.bottom_hud_target = 0.0;
                        self.set_cursor_hidden_state(true);
                    }
                }
                Task::none()
            }
            Message::TickUi => self.handle_tick_ui(),

            // Theme & Appearance Settings (Ctrl+Alt+S)
            Message::ToggleSettingsModal => {
                self.show_settings_modal = !self.show_settings_modal;
                if self.show_settings_modal {
                    self.top_bar_target = 1.0;
                    self.wake_bottom_hud_and_cursor();
                }
                Task::none()
            }
            Message::SetUiTheme(preset) => {
                self.config.ui_theme = preset;
                self.sync_palette_and_save();
                Task::none()
            }
            Message::SetFontStyle(style) => {
                self.config.font_style = style;
                self.font_set = crate::theme::font_set_for(style);
                let _ = self.config.save();
                Task::none()
            }
            Message::ToggleMangaServer => {
                if self.manga_server_running {
                    self.stop_manga_server();
                    crate::server::stop_systemd_server_service();
                    self.config.manga_server_enabled = false;
                    self.manga_server_notice = Some("Server stopped.".into());
                    self.manga_server_error = None;
                    let _ = self.config.save();
                    return Task::none();
                } else {
                    self.config.manga_server_enabled = true;
                    self.manga_server_notice = None;
                    let _ = self.config.save();
                    return self.start_manga_server();
                }
            }
            Message::StopMangaServer => {
                self.stop_manga_server();
                crate::server::stop_systemd_server_service();
                self.config.manga_server_enabled = false;
                self.manga_server_error = None;
                self.manga_server_notice = Some("Server stopped safely.".into());
                let _ = self.config.save();
                Task::none()
            }
            Message::RestartMangaServer => {
                let port = self.config.manga_server_port.max(1024);
                self.stop_manga_server();
                let _ = crate::server::clear_port_safely(port);
                self.config.manga_server_enabled = true;
                let _ = self.config.save();
                self.manga_server_notice = Some(format!("Restarted on :{port}"));
                self.manga_server_error = None;
                self.start_manga_server()
            }
            Message::ClearMangaServerPort => {
                let port = self.config.manga_server_port.max(1024);
                self.stop_manga_server();
                match crate::server::clear_port_safely(port) {
                    Ok(msg) => {
                        self.manga_server_error = None;
                        self.manga_server_notice = Some(msg);
                    }
                    Err(err) => {
                        self.manga_server_notice = None;
                        self.manga_server_error = Some(err);
                    }
                }
                Task::none()
            }
            Message::PickFreeMangaServerPort => {
                if let Some(free_port) = crate::server::pick_free_uncommon_port() {
                    let was_running = self.manga_server_running;
                    self.config.manga_server_port = free_port;
                    self.manga_server_url = crate::server::lan_url(free_port);
                    self.manga_server_error = None;
                    self.manga_server_notice = Some(format!("Switched to free port :{free_port}"));
                    let _ = self.config.save();
                    if was_running {
                        self.stop_manga_server();
                        return self.start_manga_server();
                    }
                } else {
                    self.manga_server_error = Some("No free port found.".into());
                }
                Task::none()
            }
            Message::SetMangaServerPort(port) => {
                let valid = port.max(1024);
                self.config.manga_server_port = valid;
                self.manga_server_url = crate::server::lan_url(valid);
                let _ = self.config.save();
                if self.manga_server_running {
                    self.stop_manga_server();
                    return self.start_manga_server();
                }
                Task::none()
            }
            Message::SetServerAutoStart(mode) => {
                let prev = self.config.manga_server_autostart;
                self.config.manga_server_autostart = mode;
                self.config.manga_server_enabled = mode == aether_core::ServerAutoStart::WithApp;
                let _ = self.config.save();
                let port = self.config.manga_server_port.max(1024);
                match mode {
                    aether_core::ServerAutoStart::WithSystem => {
                        if let Err(e) = crate::server::apply_system_autostart(true, port) {
                            self.manga_server_error = Some(e);
                        } else {
                            self.manga_server_error = None;
                        }
                    }
                    _ => {
                        if prev == aether_core::ServerAutoStart::WithSystem {
                            if let Err(e) = crate::server::apply_system_autostart(false, port) {
                                self.manga_server_error = Some(e);
                            }
                        }
                        if mode == aether_core::ServerAutoStart::WithApp && !self.manga_server_running {
                            return self.start_manga_server();
                        }
                    }
                }
                Task::none()
            }
            Message::CopyMangaServerUrl => {
                iced::clipboard::write(self.manga_server_url.clone())
            }
            Message::MangaServerStatusChanged {
                running,
                url,
                error,
            } => {
                self.manga_server_running = running;
                if !url.is_empty() {
                    self.manga_server_url = url;
                }
                self.manga_server_error = error;
                Task::none()
            }
            Message::SetAccentRgb(rgb) => {
                self.config.accent_rgb = rgb;
                self.accent_hsv = crate::theme::rgb_to_hsv(rgb[0], rgb[1], rgb[2]);
                self.sync_palette_and_save();
                Task::none()
            }
            Message::SetAccentHsv { h, s, v } => {
                self.accent_hsv = (h.rem_euclid(360.0), s.clamp(0.0, 1.0), v.clamp(0.0, 1.0));
                self.config.accent_rgb = crate::theme::hsv_to_rgb(
                    self.accent_hsv.0,
                    self.accent_hsv.1,
                    self.accent_hsv.2,
                );
                self.sync_palette_and_save();
                Task::none()
            }
            Message::SetAccentR(r) => {
                self.config.accent_rgb[0] = r;
                let [rr, gg, bb] = self.config.accent_rgb;
                self.accent_hsv = crate::theme::rgb_to_hsv(rr, gg, bb);
                self.sync_palette_and_save();
                Task::none()
            }
            Message::SetAccentG(g) => {
                self.config.accent_rgb[1] = g;
                let [rr, gg, bb] = self.config.accent_rgb;
                self.accent_hsv = crate::theme::rgb_to_hsv(rr, gg, bb);
                self.sync_palette_and_save();
                Task::none()
            }
            Message::SetAccentB(b) => {
                self.config.accent_rgb[2] = b;
                let [rr, gg, bb] = self.config.accent_rgb;
                self.accent_hsv = crate::theme::rgb_to_hsv(rr, gg, bb);
                self.sync_palette_and_save();
                Task::none()
            }
            Message::ResetAppearance => {
                self.config.ui_theme = aether_core::UiThemePreset::Midnight;
                self.config.font_style = aether_core::UiFontStyle::SfPro;
                self.font_set = crate::theme::font_set_for(self.config.font_style);
                self.config.accent_rgb = [10, 132, 255];
                self.accent_hsv = crate::theme::rgb_to_hsv(10, 132, 255);
                self.sync_palette_and_save();
                Task::none()
            }
            Message::ChooseHomeBgImage => {
                Task::perform(open_file_dialog(), |opt| {
                    Message::HomeBgImageSelected(opt.and_then(|v| v.into_iter().next()))
                })
            }
            Message::HomeBgImageSelected(Some(path)) => {
                if path.is_file() {
                    self.config.home_bg_image_path = Some(path);
                    self.config.home_bg_crop = [0.0, 0.0, 1.0, 1.0];
                    let _ = self.config.save();
                    return self.schedule_home_bg_rebuild();
                }
                Task::none()
            }
            Message::HomeBgImageSelected(None) => Task::none(),
            Message::ClearHomeBgImage => {
                self.home_bg_gen = self.home_bg_gen.wrapping_add(1);
                self.config.home_bg_image_path = None;
                self.home_bg_handle = None;
                let _ = self.config.save();
                Task::none()
            }
            Message::SetHomeBgBlur(v) => {
                self.config.home_bg_blur = v.clamp(0.0, 30.0);
                let _ = self.config.save();
                self.schedule_home_bg_rebuild()
            }
            Message::SetHomeBgDim(v) => {
                self.config.home_bg_dim = v.clamp(0.0, 0.95);
                let _ = self.config.save();
                Task::none()
            }
            Message::SetHomeBgFit(mode) => {
                self.config.home_bg_fit = mode;
                let _ = self.config.save();
                Task::none()
            }
            Message::SetHomeBgCropX(x) => {
                let w = self.config.home_bg_crop[2].clamp(0.1, 1.0);
                self.config.home_bg_crop[0] = x.clamp(0.0, 1.0 - w);
                let _ = self.config.save();
                self.schedule_home_bg_rebuild()
            }
            Message::SetHomeBgCropY(y) => {
                let h = self.config.home_bg_crop[3].clamp(0.1, 1.0);
                self.config.home_bg_crop[1] = y.clamp(0.0, 1.0 - h);
                let _ = self.config.save();
                self.schedule_home_bg_rebuild()
            }
            Message::SetHomeBgCropW(w) => {
                let w = w.clamp(0.1, 1.0);
                self.config.home_bg_crop[2] = w;
                self.config.home_bg_crop[0] = self.config.home_bg_crop[0].clamp(0.0, 1.0 - w);
                let _ = self.config.save();
                self.schedule_home_bg_rebuild()
            }
            Message::SetHomeBgCropH(h) => {
                let h = h.clamp(0.1, 1.0);
                self.config.home_bg_crop[3] = h;
                self.config.home_bg_crop[1] = self.config.home_bg_crop[1].clamp(0.0, 1.0 - h);
                let _ = self.config.save();
                self.schedule_home_bg_rebuild()
            }
            Message::ResetHomeBgCrop => {
                self.config.home_bg_crop = [0.0, 0.0, 1.0, 1.0];
                let _ = self.config.save();
                self.schedule_home_bg_rebuild()
            }
            Message::HomeBgReady {
                generation,
                width,
                height,
                rgba,
            } => {
                if generation == self.home_bg_gen {
                    let handle = iced::widget::image::Handle::from_rgba(width, height, rgba);
                    self.home_bg_handle = Some((width, height, handle));
                }
                Task::none()
            }
            Message::WaylandDnd(ev) => match ev {
                WaylandDndEvent::Entered => {
                    self.is_dragging_files = true;
                    Task::none()
                }
                WaylandDndEvent::Left => {
                    self.is_dragging_files = false;
                    self.hovered_drop_files.clear();
                    Task::none()
                }
                WaylandDndEvent::Dropped(paths) => {
                    self.is_dragging_files = false;
                    self.hovered_drop_files.clear();
                    self.open_dropped_paths(paths)
                }
            },
            Message::FileHovered(path) => {
                self.is_dragging_files = true;
                if !self.hovered_drop_files.contains(&path) {
                    self.hovered_drop_files.push(path);
                }
                Task::none()
            }
            Message::FilesHoveredLeft => {
                self.is_dragging_files = false;
                self.hovered_drop_files.clear();
                Task::none()
            }
            Message::FileDropped(path) => {
                self.is_dragging_files = false;
                self.hovered_drop_files.clear();
                self.open_dropped_paths(vec![path])
            }
            Message::FullscreenCursorTop(show) => {
                self.fullscreen_hud_visible = show;
                Task::none()
            }

            // Image Decode Lifecycle
            Message::FullImageDecoded {
                generation,
                frame: Ok(full_frame),
            } => {
                if generation != self.scheduler.current_generation() {
                    return Task::none();
                }
                self.error_banner = None;
                self.resize_w_val = full_frame.width;
                self.resize_h_val = full_frame.height;
                self.interactive_crop_rect =
                    Some((0, 0, full_frame.width.max(1), full_frame.height.max(1)));
                self.compare_original = false;
                self.ocr_result = None;
                self.selected_ocr_words.clear();

                let surface = self.gpu_manager.get_or_upload(&full_frame, 0);
                self.status_message = format!(
                    "{} ({}×{} • {})",
                    full_frame.metadata.file_name,
                    full_frame.width,
                    full_frame.height,
                    full_frame.metadata.format_name
                );
                self.base_surface = Some(surface.clone());
                self.active_surface = Some(surface);
                self.base_frame = Some(full_frame.clone());
                self.active_frame = Some(full_frame);
                self.edit_pipeline.reset();
                self.trigger_auto_fit();

                if self.config.show_sidebar {
                    return self.schedule_sidebar_thumbnails(
                        self.current_index.saturating_sub(4),
                        self.current_index + 8,
                    );
                }
                Task::none()
            }
            Message::FullImageDecoded {
                generation,
                frame: Err(err),
            } => {
                if generation == self.scheduler.current_generation() {
                    self.error_banner = Some(err.clone());
                    self.status_message = format!("Decode error: {}", err);
                }
                Task::none()
            }
            Message::ImageThumbReady {
                path,
                width,
                height,
                rgba,
            } => {
                self.inflight_image_thumbs.remove(&path);
                let handle = iced::widget::image::Handle::from_rgba(width, height, rgba);
                self.image_thumbs.insert(path, (width, height, handle));
                Task::none()
            }

            // Navigation, Modes & Global Chrome
            Message::NavigateBack => {
                if let Some(target) = self.nav_back_stack.pop() {
                    if let Some(cur) = self.current_nav_location() {
                        let (sx, sy) = self.compute_slide_delta(&cur, &target, true);
                        self.trigger_slide_transition(sx, sy);
                        if self.nav_forward_stack.last() != Some(&cur) {
                            self.nav_forward_stack.push(cur);
                            if self.nav_forward_stack.len() > 2 {
                                self.nav_forward_stack.remove(0);
                            }
                        }
                    }
                    return self.apply_nav_location(target);
                }
                // Sensible fallback when mouse Back is pressed without explicit history
                if self.is_viewer_overlay_mode() {
                    self.trigger_slide_transition(-180.0, 0.0);
                    if self.library_root.is_some() && !self.library_items.is_empty() {
                        return self.return_to_library();
                    }
                    return self.go_home();
                } else if self.content_type == ActiveContentType::Library {
                    self.trigger_slide_transition(-180.0, 0.0);
                    if let Some(parent) = self.library_parent_inside_roots() {
                        return self.open_library_folder(&parent);
                    }
                    return self.go_home();
                } else if self.content_type == ActiveContentType::None
                    && self.home_tab != super::messages::HomeTab::ReadingNow
                {
                    self.trigger_slide_transition(0.0, -110.0);
                    self.home_tab = super::messages::HomeTab::ReadingNow;
                    self.home_selected_root = None;
                    return Task::none();
                }
                Task::none()
            }
            Message::NavigateForward => {
                if let Some(target) = self.nav_forward_stack.pop() {
                    if let Some(cur) = self.current_nav_location() {
                        let (sx, sy) = self.compute_slide_delta(&cur, &target, false);
                        self.trigger_slide_transition(sx, sy);
                        if self.nav_back_stack.last() != Some(&cur) {
                            self.nav_back_stack.push(cur);
                            if self.nav_back_stack.len() > 2 {
                                self.nav_back_stack.remove(0);
                            }
                        }
                    }
                    return self.apply_nav_location(target);
                }
                Task::none()
            }
            Message::NextItem => self.navigate_step(1),
            Message::PrevItem => self.navigate_step(-1),
            Message::SelectIndex(idx) => self.select_index(idx),
            Message::SetMode(mode) => {
                if matches!(
                    self.content_type,
                    ActiveContentType::None | ActiveContentType::Library
                ) {
                    return Task::none();
                }
                self.mode = mode;
                self.compare_original = false;
                if mode == AppMode::ImageEditor {
                    self.crop_overlay_enabled = self.editor_tab == EditorTab::CropAndTransform;
                    if self.interactive_crop_rect.is_none() {
                        self.init_full_image_crop_border();
                    }
                    self.refresh_edited_surface();
                } else {
                    self.crop_overlay_enabled = false;
                }
                self.trigger_auto_fit();
                Task::none()
            }
            Message::ToggleSidebar => {
                if self.is_fullscreen || self.content_type == ActiveContentType::Library {
                    return Task::none();
                }
                self.config.show_sidebar = !self.config.show_sidebar;
                if self.content_type == ActiveContentType::Image {
                    self.clamp_current_image_pan();
                }
                if self.config.show_sidebar {
                    let cur = self.current_doc_page_index();
                    if self.content_type == ActiveContentType::Image {
                        return self.schedule_sidebar_thumbnails(
                            self.current_index.saturating_sub(4),
                            self.current_index + 8,
                        );
                    }
                    return self.schedule_sidebar_thumbnails(cur.saturating_sub(3), cur + 7);
                }
                Task::none()
            }
            Message::SetSidebarTab(tab) => {
                self.sidebar_tab = tab;
                Task::none()
            }
            Message::ToggleInfoPanel => {
                if self.is_fullscreen || self.content_type == ActiveContentType::Library {
                    return Task::none();
                }
                if matches!(self.mode, AppMode::ImageEditor | AppMode::OcrInspector) {
                    self.mode = match self.content_type {
                        ActiveContentType::Pdf => AppMode::PdfViewer,
                        ActiveContentType::Cbz => AppMode::ComicReader,
                        _ => AppMode::ImageViewer,
                    };
                    self.crop_overlay_enabled = false;
                    self.config.show_info_panel = true;
                } else {
                    self.config.show_info_panel = !self.config.show_info_panel;
                }
                if self.content_type == ActiveContentType::Image {
                    self.clamp_current_image_pan();
                }
                Task::none()
            }
            Message::ToggleDiagnosticsModal => {
                self.show_diagnostics_modal = !self.show_diagnostics_modal;
                if self.show_diagnostics_modal {
                    self.diagnostics = PlatformDiagnostics::detect(self.config.gpu_backend);
                }
                Task::none()
            }
            Message::ToggleFullscreen => {
                self.is_fullscreen = !self.is_fullscreen;
                self.fullscreen_hud_visible = false;
                if self.content_type == ActiveContentType::Image {
                    self.trigger_auto_fit();
                }
                if self.is_fullscreen {
                    self.hide_hud_and_cursor_for_reading();
                } else {
                    self.wake_bottom_hud_and_cursor();
                }
                let mode = if self.is_fullscreen {
                    iced::window::Mode::Fullscreen
                } else {
                    iced::window::Mode::Windowed
                };
                iced::window::get_latest().and_then(move |id| iced::window::change_mode(id, mode))
            }
            Message::HandleEscape => {
                if self.context_menu.is_some() {
                    self.context_menu = None;
                    return Task::none();
                }
                if (self.library_select_mode || !self.library_selected.is_empty())
                    && self.content_type == ActiveContentType::Library
                {
                    self.library_select_mode = false;
                    self.library_selected.clear();
                    self.library_selection_anchor = None;
                    return Task::none();
                }
                if self.page_jump_editing {
                    self.page_jump_editing = false;
                    return Task::none();
                }
                if self.show_settings_modal {
                    self.show_settings_modal = false;
                    return Task::none();
                }
                if self.show_diagnostics_modal {
                    self.show_diagnostics_modal = false;
                    return Task::none();
                }
                if self.is_fullscreen {
                    self.is_fullscreen = false;
                    self.fullscreen_hud_visible = false;
                    if self.content_type == ActiveContentType::Image {
                        self.trigger_auto_fit();
                    }
                    return iced::window::get_latest().and_then(|id| {
                        iced::window::change_mode(id, iced::window::Mode::Windowed)
                    });
                }
                if self.content_type == ActiveContentType::Library
                    && self.last_reading_session.is_some()
                {
                    return self.resume_reading();
                }
                if self.mode == AppMode::ImageEditor || self.mode == AppMode::OcrInspector {
                    self.mode = match self.content_type {
                        ActiveContentType::Pdf => AppMode::PdfViewer,
                        ActiveContentType::Cbz => AppMode::ComicReader,
                        _ => AppMode::ImageViewer,
                    };
                    self.crop_overlay_enabled = false;
                    self.compare_original = false;
                    self.selected_ocr_words.clear();
                    return Task::none();
                }
                if self.sidebar_tab == SidebarTab::Search && self.config.show_sidebar {
                    self.sidebar_tab = SidebarTab::Pages;
                }
                Task::none()
            }

            // Image Zoom & Strict In-Frame Pan
            Message::ZoomIn => {
                if matches!(self.content_type, ActiveContentType::Pdf | ActiveContentType::Cbz) {
                    let (vp_w, vp_h) = self.effective_viewport_size();
                    return self.handle_doc_zoom_at(1.2, 0.0, vp_h * 0.5, vp_w, vp_h);
                }
                if let Some(surface) = &self.active_surface {
                    let (vp_w, vp_h) = self.effective_viewport_size();
                    let bounds = Rectangle::new(Point::ORIGIN, Size::new(vp_w, vp_h));
                    let placement = compute_image_placement(
                        bounds,
                        surface.width,
                        surface.height,
                        self.zoom_mode,
                        self.zoom_scale,
                        self.pan_x,
                        self.pan_y,
                        self.crop_overlay_enabled && self.mode == AppMode::ImageEditor,
                    );
                    let next = (placement.effective_scale * 1.22).clamp(placement.fit_scale, 32.0);
                    self.zoom_mode = ZoomMode::Custom;
                    self.zoom_scale = next;
                    self.clamp_current_image_pan();
                }
                Task::none()
            }
            Message::ZoomOut => {
                if matches!(self.content_type, ActiveContentType::Pdf | ActiveContentType::Cbz) {
                    let (vp_w, vp_h) = self.effective_viewport_size();
                    return self.handle_doc_zoom_at(1.0 / 1.2, 0.0, vp_h * 0.5, vp_w, vp_h);
                }
                if let Some(surface) = &self.active_surface {
                    let (vp_w, vp_h) = self.effective_viewport_size();
                    let bounds = Rectangle::new(Point::ORIGIN, Size::new(vp_w, vp_h));
                    let placement = compute_image_placement(
                        bounds,
                        surface.width,
                        surface.height,
                        self.zoom_mode,
                        self.zoom_scale,
                        self.pan_x,
                        self.pan_y,
                        self.crop_overlay_enabled && self.mode == AppMode::ImageEditor,
                    );
                    let next = placement.effective_scale / 1.22;
                    if next <= placement.fit_scale * 1.02 {
                        self.trigger_auto_fit();
                    } else {
                        self.zoom_mode = ZoomMode::Custom;
                        self.zoom_scale = next;
                        self.clamp_current_image_pan();
                    }
                }
                Task::none()
            }
            Message::ToggleFitOrActual => {
                if matches!(self.content_type, ActiveContentType::Pdf | ActiveContentType::Cbz) {
                    let (vp_w, vp_h) = self.effective_viewport_size();
                    let target = if (self.doc_zoom - 1.0).abs() < 0.05 {
                        1.5
                    } else {
                        1.0
                    };
                    let factor = target / self.doc_zoom.max(0.1);
                    let t = self.handle_doc_zoom_at(factor, 0.0, vp_h * 0.5, vp_w, vp_h);
                    self.save_current_doc_zoom(true);
                    return t;
                }
                if self.zoom_mode == ZoomMode::FitWindow {
                    self.zoom_mode = ZoomMode::ActualSize;
                    self.zoom_scale = 1.0;
                    self.pan_x = 0.0;
                    self.pan_y = 0.0;
                } else {
                    self.trigger_auto_fit();
                }
                Task::none()
            }
            Message::SetZoomMode(mode) => {
                if matches!(self.content_type, ActiveContentType::Pdf | ActiveContentType::Cbz) {
                    let (vp_w, vp_h) = self.effective_viewport_size();
                    let factor = 1.0 / self.doc_zoom.max(0.1);
                    self.doc_pan_x = 0.0;
                    return self.handle_doc_zoom_at(factor, 0.0, vp_h * 0.5, vp_w, vp_h);
                }
                self.zoom_mode = mode;
                self.pan_x = 0.0;
                self.pan_y = 0.0;
                if mode == ZoomMode::ActualSize {
                    self.zoom_scale = 1.0;
                }
                Task::none()
            }
            Message::ViewportZoomAt {
                scale,
                pan_x,
                pan_y,
            } => {
                self.zoom_mode = ZoomMode::Custom;
                self.zoom_scale = scale;
                self.pan_x = pan_x;
                self.pan_y = pan_y;
                Task::none()
            }
            Message::ViewportPan { pan_x, pan_y } => {
                self.pan_x = pan_x;
                self.pan_y = pan_y;
                Task::none()
            }

            // Document Viewport Messages (PDF & CBZ)
            Message::CycleDocLayoutMode => {
                if matches!(self.content_type, ActiveContentType::Pdf | ActiveContentType::Cbz) {
                    self.doc_layout_mode = self.doc_layout_mode.next();
                    self.doc_pan_x = 0.0;
                    return self.jump_doc_to_page(self.current_doc_page_index());
                }
                Task::none()
            }
            Message::SetDocLayoutMode(mode) => {
                self.doc_layout_mode = mode;
                self.doc_pan_x = 0.0;
                self.jump_doc_to_page(self.current_doc_page_index())
            }
            Message::ToggleReadingDirection => {
                // RTL disabled — always Left-to-Right
                self.cbz_direction = ReadingDirection::LeftToRight;
                Task::none()
            }
            Message::ToggleDocGap => {
                self.doc_page_gap = if self.doc_page_gap > 0.0 { 0.0 } else { 12.0 };
                self.jump_doc_to_page(self.current_doc_page_index())
            }
            Message::DocRotateCw => {
                if self.content_type == ActiveContentType::Pdf {
                    self.doc_rotation_deg = (self.doc_rotation_deg + 90).rem_euclid(360);
                    self.doc_page_textures.clear();
                    self.doc_inflight_pages.clear();
                    return self.jump_doc_to_page(self.pdf_page_index);
                } else if self.content_type == ActiveContentType::Image {
                    self.apply_geometric_edit(EditOperation::Rotate90Cw);
                }
                Task::none()
            }
            Message::DocWheelScroll {
                delta_px,
                vp_w,
                vp_h,
            } => self.handle_doc_wheel_scroll(delta_px, vp_w, vp_h),
            Message::DocPanDelta { dx, dy, vp_w, vp_h } => {
                self.handle_doc_pan_delta(dx, dy, vp_w, vp_h)
            }
            Message::DocZoomAt {
                factor,
                cursor_x_rel,
                cursor_y_rel,
                vp_w,
                vp_h,
            } => self.handle_doc_zoom_at(factor, cursor_x_rel, cursor_y_rel, vp_w, vp_h),
            Message::DocScrubStart => {
                self.doc_is_scrubbing = true;
                self.top_bar_target = 0.0;
                self.doc_scroll_velocity = 0.0;
                Task::none()
            }
            Message::DocScrubToRatio(ratio) => {
                let (vp_w, vp_h) = (self.doc_vp_width, self.doc_vp_height);
                let layout = self.build_doc_layout(vp_w);
                let max_scroll = layout.max_scroll_y(vp_h as f64);
                self.doc_scroll_y = ratio.clamp(0.0, 1.0) * max_scroll;
                let cur = layout.page_at_y(self.doc_scroll_y + vp_h as f64 * 0.35);
                self.set_current_doc_page_index(cur);
                self.active_doc_center.store(cur, Ordering::Relaxed);
                self.sidebar_scroll_ratio = ratio.clamp(0.0, 1.0);
                Task::none()
            }
            Message::DocScrubEnd => {
                self.doc_is_scrubbing = false;
                self.schedule_visible_doc_pages()
            }
            Message::DocJumpToPage(idx) => self.jump_doc_to_page(idx),
            Message::DocViewportBounds(w, h) => {
                let changed =
                    (self.doc_vp_width - w).abs() > 2.0 || (self.doc_vp_height - h).abs() > 2.0;
                self.doc_vp_width = w.max(64.0);
                self.doc_vp_height = h.max(64.0);
                if changed
                    && matches!(self.content_type, ActiveContentType::Pdf | ActiveContentType::Cbz)
                {
                    return self.schedule_visible_doc_pages();
                }
                Task::none()
            }
            Message::DocPageRendered {
                doc_id,
                page_index,
                dpi,
                rotation_deg,
                frame,
            } => {
                self.handle_doc_page_rendered(doc_id, page_index, dpi, rotation_deg, frame);
                Task::none()
            }
            Message::DocPageRenderFailed {
                doc_id,
                page_index,
                dpi,
            } => {
                if doc_id == self.doc_id {
                    self.doc_inflight_pages.remove(&(page_index, dpi));
                }
                Task::none()
            }
            Message::DocThumbReady {
                doc_id,
                page_index,
                width,
                height,
                rgba,
            } => {
                self.doc_inflight_thumbs.remove(&page_index);
                if doc_id == self.doc_id {
                    self.insert_doc_thumb(page_index, width, height, rgba);
                }
                Task::none()
            }
            Message::DocThumbFailed { doc_id, page_index } => {
                if doc_id == self.doc_id {
                    self.doc_inflight_thumbs.remove(&page_index);
                }
                Task::none()
            }
            Message::TickDocPhysics => self.handle_tick_ui(),

            // Virtualized Sidebar
            Message::SidebarScrollToRatio(ratio) => {
                self.sidebar_scroll_ratio = ratio.clamp(0.0, 1.0);
                Task::none()
            }
            Message::SidebarVisibleRange { start, end } => {
                self.schedule_sidebar_thumbnails(start, end)
            }

            // PDF Structure & Search
            Message::PdfMovePageUp(idx) => {
                if idx > 0 {
                    if let Some(pdf) = &mut self.pdf_doc {
                        if pdf.move_page(idx, idx - 1) {
                            self.doc_page_textures.clear();
                            self.doc_inflight_pages.clear();
                            self.doc_thumbs.clear();
                            self.doc_thumb_view_map.clear();
                            self.doc_aspect_overrides.clear();
                            return self.jump_doc_to_page(idx - 1);
                        }
                    }
                }
                Task::none()
            }
            Message::PdfMovePageDown(idx) => {
                if let Some(pdf) = &mut self.pdf_doc {
                    if idx + 1 < pdf.page_count() && pdf.move_page(idx, idx + 1) {
                        self.doc_page_textures.clear();
                        self.doc_inflight_pages.clear();
                        self.doc_thumbs.clear();
                        self.doc_thumb_view_map.clear();
                        self.doc_aspect_overrides.clear();
                        return self.jump_doc_to_page(idx + 1);
                    }
                }
                Task::none()
            }
            Message::PdfDeletePage(idx) => {
                if let Some(pdf) = &mut self.pdf_doc {
                    if pdf.delete_page(idx) {
                        let next_idx = idx.min(pdf.page_count().saturating_sub(1));
                        self.doc_page_textures.clear();
                        self.doc_inflight_pages.clear();
                        self.doc_thumbs.clear();
                        self.doc_thumb_view_map.clear();
                        self.doc_aspect_overrides.clear();
                        return self.jump_doc_to_page(next_idx);
                    }
                }
                Task::none()
            }
            Message::PdfJumpToPageInput(val) => {
                self.pdf_page_input = val;
                Task::none()
            }
            Message::PdfJumpSubmit => {
                if let (Ok(page_num), Some(pdf)) =
                    (self.pdf_page_input.trim().parse::<usize>(), &self.pdf_doc)
                {
                    if page_num >= 1 && page_num <= pdf.page_count() {
                        return self.jump_doc_to_page(page_num - 1);
                    }
                }
                Task::none()
            }
            Message::PdfRequestSave => {
                let default_name = self
                    .pdf_doc
                    .as_ref()
                    .map(|d| format!("edited_{}", d.title))
                    .unwrap_or_else(|| "modified.pdf".into());
                Task::perform(
                    save_file_dialog(default_name, vec!["pdf"]),
                    Message::PdfSaveTo,
                )
            }
            Message::PdfSaveTo(Some(target)) => {
                if let Some(pdf) = &mut self.pdf_doc {
                    match pdf.save_reordered(&target) {
                        Ok(()) => {
                            self.status_message = format!("Saved PDF to '{}'", target.display());
                        }
                        Err(e) => self.error_banner = Some(e.to_string()),
                    }
                }
                Task::none()
            }
            Message::PdfSaveTo(None) => Task::none(),
            Message::OpenSearch => {
                if self.content_type == ActiveContentType::Pdf {
                    self.config.show_sidebar = true;
                    self.sidebar_tab = SidebarTab::Search;
                }
                Task::none()
            }
            Message::SearchQueryChanged(q) => {
                self.doc_search_query = q;
                Task::none()
            }
            Message::SearchSubmit => self.start_pdf_search(),
            Message::SearchFinished { doc_id, hits } => {
                if doc_id == self.doc_id {
                    self.doc_search_running = false;
                    self.doc_search_current = 0;
                    let first_page = hits.first().map(|h| h.page_index);
                    self.doc_search_hits = hits;
                    if let Some(p) = first_page {
                        return self.jump_doc_to_page(p);
                    }
                }
                Task::none()
            }
            Message::SearchNextHit => {
                if !self.doc_search_hits.is_empty() {
                    self.doc_search_current =
                        (self.doc_search_current + 1) % self.doc_search_hits.len();
                    let p = self.doc_search_hits[self.doc_search_current].page_index;
                    return self.jump_doc_to_page(p);
                }
                Task::none()
            }
            Message::SearchPrevHit => {
                if !self.doc_search_hits.is_empty() {
                    let len = self.doc_search_hits.len();
                    self.doc_search_current = (self.doc_search_current + len - 1) % len;
                    let p = self.doc_search_hits[self.doc_search_current].page_index;
                    return self.jump_doc_to_page(p);
                }
                Task::none()
            }
            Message::SearchJumpToHit(hit_idx) => {
                if let Some(hit) = self.doc_search_hits.get(hit_idx) {
                    self.doc_search_current = hit_idx;
                    let p = hit.page_index;
                    return self.jump_doc_to_page(p);
                }
                Task::none()
            }

            // Revamped 3-Tab Editor (Preserves Pending Crop Across Tabs!)
            Message::SetEditorTab(tab) => {
                self.editor_tab = tab;
                self.crop_overlay_enabled =
                    tab == EditorTab::CropAndTransform && self.mode == AppMode::ImageEditor;
                // Re-evaluate preview: full uncropped frame on Crop tab, cropped preview on Adjust/Export tabs.
                self.refresh_edited_surface();
                self.trigger_auto_fit();
                Task::none()
            }
            Message::ToggleCropOverlay(enabled) => {
                self.crop_overlay_enabled = enabled;
                if enabled && self.interactive_crop_rect.is_none() {
                    self.init_full_image_crop_border();
                }
                self.clamp_current_image_pan();
                Task::none()
            }
            Message::ToggleCompareOriginal(cmp) => {
                self.compare_original = cmp;
                Task::none()
            }
            Message::InteractiveCropChanged { x, y, w, h } => {
                self.interactive_crop_rect = Some((x, y, w, h));
                Task::none()
            }
            Message::ScrubCropX(nx) => {
                if let Some(base) = &self.base_frame {
                    let (fw, fh) = self.edit_pipeline.geometric_dimensions(base.width, base.height);
                    let (_, cy, cw, ch) = self.interactive_crop_rect.unwrap_or((0, 0, fw, fh));
                    let clamped_x = nx.min(fw.saturating_sub(1));
                    let clamped_w = cw.min(fw.saturating_sub(clamped_x)).max(1);
                    self.interactive_crop_rect = Some((clamped_x, cy, clamped_w, ch));
                }
                Task::none()
            }
            Message::ScrubCropY(ny) => {
                if let Some(base) = &self.base_frame {
                    let (fw, fh) = self.edit_pipeline.geometric_dimensions(base.width, base.height);
                    let (cx, _, cw, ch) = self.interactive_crop_rect.unwrap_or((0, 0, fw, fh));
                    let clamped_y = ny.min(fh.saturating_sub(1));
                    let clamped_h = ch.min(fh.saturating_sub(clamped_y)).max(1);
                    self.interactive_crop_rect = Some((cx, clamped_y, cw, clamped_h));
                }
                Task::none()
            }
            Message::ScrubCropW(nw) => {
                if let Some(base) = &self.base_frame {
                    let (fw, fh) = self.edit_pipeline.geometric_dimensions(base.width, base.height);
                    let (cx, cy, _, ch) = self.interactive_crop_rect.unwrap_or((0, 0, fw, fh));
                    let clamped_w = nw.clamp(1, fw.saturating_sub(cx));
                    let clamped_h = if let Some((rw, rh)) = self.crop_aspect.ratio() {
                        ((clamped_w * rh) / rw).clamp(1, fh.saturating_sub(cy))
                    } else {
                        ch
                    };
                    self.interactive_crop_rect = Some((cx, cy, clamped_w, clamped_h));
                }
                Task::none()
            }
            Message::ScrubCropH(nh) => {
                if let Some(base) = &self.base_frame {
                    let (fw, fh) = self.edit_pipeline.geometric_dimensions(base.width, base.height);
                    let (cx, cy, cw, _) = self.interactive_crop_rect.unwrap_or((0, 0, fw, fh));
                    let clamped_h = nh.clamp(1, fh.saturating_sub(cy));
                    let clamped_w = if let Some((rw, rh)) = self.crop_aspect.ratio() {
                        ((clamped_h * rw) / rh).clamp(1, fw.saturating_sub(cx))
                    } else {
                        cw
                    };
                    self.interactive_crop_rect = Some((cx, cy, clamped_w, clamped_h));
                }
                Task::none()
            }
            Message::SetCropAspect(preset) => {
                self.set_crop_aspect_preset(preset);
                Task::none()
            }
            Message::CommitCrop => {
                if self.mode == AppMode::ImageEditor
                    && self.editor_tab == EditorTab::CropAndTransform
                    && self.crop_overlay_enabled
                {
                    if let Some((x, y, width, height)) = self.interactive_crop_rect {
                        self.apply_geometric_edit(EditOperation::Crop {
                            x,
                            y,
                            width,
                            height,
                        });
                    }
                }
                Task::none()
            }
            Message::ResetCropBoxToFull => {
                self.init_full_image_crop_border();
                self.refresh_edited_surface();
                Task::none()
            }
            Message::ApplyEdit(op) => {
                if self.content_type == ActiveContentType::Pdf {
                    if matches!(op, EditOperation::Rotate90Cw) {
                        return self.update(Message::DocRotateCw);
                    }
                    return Task::none();
                }
                if self.content_type == ActiveContentType::Image {
                    self.apply_geometric_edit(op);
                }
                Task::none()
            }
            Message::SetBrightness(v) => {
                self.apply_adjustment_update(|a| a.brightness = v.clamp(-100, 100));
                Task::none()
            }
            Message::SetContrast(v) => {
                self.apply_adjustment_update(|a| a.contrast = v.clamp(-100, 100));
                Task::none()
            }
            Message::SetSaturation(v) => {
                self.apply_adjustment_update(|a| a.saturation = v.clamp(-100, 100));
                Task::none()
            }
            Message::SetTemperature(v) => {
                self.apply_adjustment_update(|a| a.temperature = v.clamp(-100, 100));
                Task::none()
            }
            Message::SetSharpen(v) => {
                self.apply_adjustment_update(|a| a.sharpen = v.clamp(0, 100));
                Task::none()
            }
            Message::ToggleGrayscale => {
                self.apply_adjustment_update(|a| a.grayscale = !a.grayscale);
                Task::none()
            }
            Message::ToggleInvert => {
                self.apply_adjustment_update(|a| a.invert = !a.invert);
                Task::none()
            }
            Message::ToggleAutoEnhance => {
                self.apply_adjustment_update(|a| a.auto_enhance = !a.auto_enhance);
                Task::none()
            }
            Message::ResetAdjustments => {
                self.edit_pipeline.reset_adjustments();
                self.refresh_edited_surface();
                Task::none()
            }
            Message::ScrubResizeW(nw) => {
                let nw = nw.clamp(16, 16384);
                if self.resize_keep_aspect {
                    if let Some(frame) = &self.active_frame {
                        let ratio = frame.height as f32 / frame.width.max(1) as f32;
                        self.resize_h_val = ((nw as f32 * ratio).round() as u32).clamp(16, 16384);
                    }
                }
                self.resize_w_val = nw;
                Task::none()
            }
            Message::ScrubResizeH(nh) => {
                let nh = nh.clamp(16, 16384);
                if self.resize_keep_aspect {
                    if let Some(frame) = &self.active_frame {
                        let ratio = frame.width as f32 / frame.height.max(1) as f32;
                        self.resize_w_val = ((nh as f32 * ratio).round() as u32).clamp(16, 16384);
                    }
                }
                self.resize_h_val = nh;
                Task::none()
            }
            Message::ApplyResizePercent(pct) => {
                self.apply_resize_percent(pct);
                Task::none()
            }
            Message::ToggleKeepAspect(keep) => {
                self.resize_keep_aspect = keep;
                Task::none()
            }
            Message::SetResizeFilter(filter) => {
                self.resize_filter = filter;
                Task::none()
            }
            Message::ApplyResize => {
                // Commit pending crop first if active so resize matches what user sees!
                if let Some((x, y, width, height)) = self.pending_crop_rect() {
                    self.edit_pipeline.push(EditOperation::Crop {
                        x,
                        y,
                        width,
                        height,
                    });
                }
                let op = EditOperation::Resize {
                    width: self.resize_w_val.max(1),
                    height: self.resize_h_val.max(1),
                    filter: self.resize_filter,
                };
                self.apply_geometric_edit(op);
                Task::none()
            }
            Message::SetExportFormat(fmt) => {
                self.export_format = fmt;
                Task::none()
            }
            Message::SetExportQuality(q) => {
                self.export_quality = q.clamp(1, 100) as u8;
                Task::none()
            }
            Message::UndoEdit => {
                if self.edit_pipeline.undo() {
                    self.compare_original = false;
                    self.init_full_image_crop_border();
                    self.refresh_edited_surface();
                    self.trigger_auto_fit();
                }
                Task::none()
            }
            Message::RedoEdit => {
                if self.edit_pipeline.redo() {
                    self.compare_original = false;
                    self.init_full_image_crop_border();
                    self.refresh_edited_surface();
                    self.trigger_auto_fit();
                }
                Task::none()
            }
            Message::ResetEdits => {
                self.compare_original = false;
                self.edit_pipeline.reset();
                self.init_full_image_crop_border();
                self.refresh_edited_surface();
                self.trigger_auto_fit();
                Task::none()
            }
            Message::RequestSaveAs => {
                if self.content_type == ActiveContentType::Pdf {
                    return self.update(Message::PdfRequestSave);
                }
                if self.active_frame.is_none() {
                    return Task::none();
                }
                let ext = self.export_format.extension();
                let stem = self
                    .active_frame
                    .as_ref()
                    .and_then(|f| {
                        Path::new(&f.metadata.file_name)
                            .file_stem()
                            .map(|s| s.to_string_lossy().to_string())
                    })
                    .unwrap_or_else(|| "image".into());
                let default_name = format!("edited_{}.{}", stem, ext);
                Task::perform(
                    save_file_dialog(default_name, vec![ext, "png", "jpg", "webp", "tiff", "qoi"]),
                    Message::SaveImageTo,
                )
            }
            Message::SaveImageTo(Some(target)) => {
                // Always export with pending crop included so output matches user's selection!
                let frame_to_save = if let Some(base) = &self.base_frame {
                    self.edit_pipeline
                        .evaluate_with_optional_crop(base, self.pending_crop_rect())
                        .ok()
                } else {
                    self.active_frame.clone()
                };
                if let Some(frame) = frame_to_save {
                    match NonDestructivePipeline::export_frame(&frame, &target, self.export_quality)
                    {
                        Ok(()) => {
                            self.status_message = format!("Exported to '{}'", target.display());
                        }
                        Err(e) => self.error_banner = Some(e.to_string()),
                    }
                }
                Task::none()
            }
            Message::SaveImageTo(None) => Task::none(),

            // OCR & Live Text Spotlight Selection
            Message::RunOcrCurrent => {
                let Some(frame) = self.active_frame.clone() else {
                    return Task::none();
                };
                self.mode = AppMode::OcrInspector;
                self.crop_overlay_enabled = false;
                self.ocr_running = true;
                self.selected_ocr_words.clear();
                self.status_message = "Running OCR (AR/EN)...".into();
                let token = self.scheduler.start_ocr_job();
                let engine = self.ocr_engine.clone();
                let lang = self.config.ocr_language;

                Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || {
                            engine
                                .recognize_frame(&frame, lang, &token)
                                .map_err(|e| e.to_string())
                        })
                        .await
                        .map_err(|e| e.to_string())?
                    },
                    Message::OcrFinished,
                )
            }
            Message::CancelOcr => {
                self.scheduler.cancel_ocr_job();
                self.ocr_running = false;
                self.status_message = "OCR cancelled".into();
                Task::none()
            }
            Message::OcrFinished(Ok(result)) => {
                self.ocr_running = false;
                self.error_banner = None;
                self.selected_ocr_words.clear();
                self.status_message = format!(
                    "OCR finished in {} ms ({} blocks)",
                    result.inference_ms,
                    result.blocks.len()
                );
                self.selected_ocr_block = result.blocks.first().map(|b| b.id);
                self.ocr_result = Some(result);
                Task::none()
            }
            Message::OcrFinished(Err(err)) => {
                self.ocr_running = false;
                self.error_banner = Some(err);
                Task::none()
            }
            Message::SelectOcrBlock(id) => {
                self.selected_ocr_block = Some(id);
                Task::none()
            }
            Message::OcrSelectBlockWords(block_id) => {
                self.selected_ocr_block = Some(block_id);
                self.selected_ocr_words.clear();
                if let Some(res) = &self.ocr_result {
                    if let Some(block) = res.blocks.iter().find(|b| b.id == block_id) {
                        for wi in 0..block.words.len() {
                            self.selected_ocr_words.insert((block_id, wi));
                        }
                    }
                }
                Task::none()
            }
            Message::OcrSetSelectedWords(set) => {
                self.selected_ocr_words = set;
                Task::none()
            }
            Message::OcrClearSelection => {
                self.selected_ocr_words.clear();
                Task::none()
            }
            Message::CycleOcrLanguage => {
                self.config.ocr_language = match self.config.ocr_language {
                    OcrLanguageMode::ArabicAndEnglish => OcrLanguageMode::ArabicOnly,
                    OcrLanguageMode::ArabicOnly => OcrLanguageMode::EnglishOnly,
                    OcrLanguageMode::EnglishOnly => OcrLanguageMode::Auto,
                    OcrLanguageMode::Auto => OcrLanguageMode::ArabicAndEnglish,
                };
                let _ = self.config.save();
                Task::none()
            }
            Message::CopyOcrSelection => {
                if self.mode == AppMode::OcrInspector {
                    let txt = self.selected_ocr_text_joined();
                    if !txt.is_empty() {
                        self.status_message = "Copied selected OCR text".into();
                        return iced::clipboard::write(txt);
                    }
                }
                Task::none()
            }
            Message::CopyAllOcrText => {
                if let Some(res) = &self.ocr_result {
                    self.status_message = "Copied all OCR text".into();
                    return iced::clipboard::write(res.full_text.clone());
                }
                Task::none()
            }
            Message::RequestExportSearchablePdf => Task::perform(
                save_file_dialog("searchable_ocr_output.pdf".to_string(), vec!["pdf"]),
                Message::ExportSearchablePdfTo,
            ),
            Message::ExportSearchablePdfTo(Some(target)) => {
                if let Some(ocr) = &self.ocr_result {
                    match OcrEngine::export_searchable_pdf(ocr, &target) {
                        Ok(()) => {
                            self.status_message =
                                format!("Exported searchable PDF to '{}'", target.display());
                        }
                        Err(e) => self.error_banner = Some(e.to_string()),
                    }
                }
                Task::none()
            }
            Message::ExportSearchablePdfTo(None) => Task::none(),
        }
    }

    fn clamp_current_image_pan(&mut self) {
        if let Some(surface) = &self.active_surface {
            let (vp_w, vp_h) = self.effective_viewport_size();
            let bounds = Rectangle::new(Point::ORIGIN, Size::new(vp_w, vp_h));
            let p = compute_image_placement(
                bounds,
                surface.width,
                surface.height,
                self.zoom_mode,
                self.zoom_scale,
                self.pan_x,
                self.pan_y,
                self.crop_overlay_enabled && self.mode == AppMode::ImageEditor,
            );
            self.pan_x = p.clamped_pan_x;
            self.pan_y = p.clamped_pan_y;
            if self.zoom_mode == ZoomMode::Custom && p.effective_scale <= p.fit_scale * 1.005 {
                self.zoom_mode = ZoomMode::FitWindow;
                self.pan_x = 0.0;
                self.pan_y = 0.0;
            }
        }
    }

    fn open_dropped_paths(&mut self, paths: Vec<PathBuf>) -> Task<Message> {
        let Some(first) = paths.first().cloned() else {
            return Task::none();
        };
        if first.is_dir() {
            return self.open_directory(&first);
        }
        if paths.len() > 1 {
            self.directory_files = paths;
            self.current_index = 0;
        } else {
            self.directory_files.clear();
        }
        self.load_path_command(first)
    }

    pub fn open_directory(&mut self, dir: &Path) -> Task<Message> {
        // Prefer unified Manga/CBZ/PDF/Folder Library Grid when chapters/documents exist!
        let lib_entries = super::library::scan_library_entries(dir, &self.config, &self.tracker);
        if !lib_entries.is_empty() {
            return self.open_library_folder(dir);
        }
        self.open_loose_images_in_folder(dir)
    }

    pub fn load_path_command(&mut self, path: PathBuf) -> Task<Message> {
        if !path.exists() {
            self.error_banner = Some(format!("File not found: {}", path.display()));
            return Task::none();
        }
        self.error_banner = None;
        self.home_chapter_covers.clear();
        self.home_inflight_chapter_covers.clear();
        if !self.anonymous_mode {
            self.config.record_recent_file(&path);
            let _ = self.config.save();
        }

        // Open image-folder chapters natively inside the virtualized comic/chapter reader!
        if path.is_dir() && super::library::folder_contains_supported_image(&path) {
            return match CbzDocument::open(&path) {
                Ok(doc) => {
                    self.discover_sibling_chapters(&path);
                    self.reset_document_view_state();
                    self.directory_files.clear();
                    self.ocr_result = None;
                    self.selected_ocr_words.clear();
                    let saved_page = self
                        .library_root
                        .as_ref()
                        .and_then(|r| {
                            if self.tracker.is_folder_tracked(r) {
                                self.tracker.chapter_progress(r, &path).map(|c| c.page)
                            } else {
                                None
                            }
                        })
                        .or_else(|| self.config.get_bookmark(&path))
                        .unwrap_or(0);
                    let start_page = saved_page.min(doc.page_count().saturating_sub(1));
                    self.doc_page_gap = 0.0;
                    self.doc_layout_mode = DocumentLayoutMode::ContinuousVertical;
                    self.cbz_doc = Some(doc);
                    self.pdf_doc = None;
                    self.content_type = ActiveContentType::Cbz;
                    self.mode = AppMode::ComicReader;
                    self.sidebar_tab = SidebarTab::Pages;
                    self.active_surface = None;
                    self.base_surface = None;
                    self.doc_zoom = self.restore_doc_zoom_for(&path);
                    self.top_bar_target = 0.0;
                    self.top_bar_anim = 0.0;
                    self.jump_doc_to_page(start_page)
                }
                Err(e) => {
                    self.error_banner = Some(e.to_string());
                    Task::none()
                }
            };
        }

        let mut header = [0u8; 64];
        if let Ok(mut f) = fs::File::open(&path) {
            let _ = std::io::Read::read(&mut f, &mut header);
        }

        match FormatRegistry::detect(&path, &header) {
            Some(DetectedFormat::Pdf) | Some(DetectedFormat::Epub) => match PdfDocumentHandle::open(&path) {
                Ok(doc) => {
                    self.discover_sibling_chapters(&path);
                    self.reset_document_view_state();
                    self.directory_files.clear();
                    self.ocr_result = None;
                    self.selected_ocr_words.clear();
                    let saved_page = self
                        .library_root
                        .as_ref()
                        .and_then(|r| {
                            if self.tracker.is_folder_tracked(r) {
                                self.tracker.chapter_progress(r, &path).map(|c| c.page)
                            } else {
                                None
                            }
                        })
                        .or_else(|| self.config.get_bookmark(&path))
                        .unwrap_or(0);
                    let start_page = saved_page.min(doc.page_count().saturating_sub(1));
                    self.doc_outline = doc.outline.clone();
                    self.doc_page_gap = 12.0;
                    self.doc_layout_mode = DocumentLayoutMode::ContinuousVertical;
                    self.pdf_doc = Some(doc);
                    self.cbz_doc = None;
                    self.content_type = ActiveContentType::Pdf;
                    self.mode = AppMode::PdfViewer;
                    self.sidebar_tab = SidebarTab::Pages;
                    self.active_surface = None;
                    self.base_surface = None;
                    self.doc_zoom = self.restore_doc_zoom_for(&path);
                    self.top_bar_target = 0.0;
                    self.top_bar_anim = 0.0;
                    return self.jump_doc_to_page(start_page);
                }
                Err(e) => {
                    self.error_banner = Some(e.to_string());
                    Task::none()
                }
            },
            Some(DetectedFormat::Cbz) => match CbzDocument::open(&path) {
                Ok(doc) => {
                    self.discover_sibling_chapters(&path);
                    self.reset_document_view_state();
                    self.directory_files.clear();
                    self.ocr_result = None;
                    self.selected_ocr_words.clear();
                    let saved_page = self
                        .library_root
                        .as_ref()
                        .and_then(|r| {
                            if self.tracker.is_folder_tracked(r) {
                                self.tracker.chapter_progress(r, &path).map(|c| c.page)
                            } else {
                                None
                            }
                        })
                        .or_else(|| self.config.get_bookmark(&path))
                        .unwrap_or(0);
                    let start_page = saved_page.min(doc.page_count().saturating_sub(1));
                    self.doc_page_gap = 0.0;
                    self.doc_layout_mode = DocumentLayoutMode::ContinuousVertical;
                    self.cbz_doc = Some(doc);
                    self.pdf_doc = None;
                    self.content_type = ActiveContentType::Cbz;
                    self.mode = AppMode::ComicReader;
                    self.sidebar_tab = SidebarTab::Pages;
                    self.active_surface = None;
                    self.base_surface = None;
                    self.doc_zoom = self.restore_doc_zoom_for(&path);
                    self.top_bar_target = 0.0;
                    self.top_bar_anim = 0.0;
                    return self.jump_doc_to_page(start_page);
                }
                Err(e) => {
                    self.error_banner = Some(e.to_string());
                    Task::none()
                }
            },
            _ => {
                self.reset_document_view_state();
                self.pdf_doc = None;
                self.cbz_doc = None;
                self.content_type = ActiveContentType::Image;
                if matches!(self.mode, AppMode::PdfViewer | AppMode::ComicReader) {
                    self.mode = AppMode::ImageViewer;
                }

                if self.directory_files.is_empty() || !self.directory_files.contains(&path) {
                    if let Some(parent) = path.parent() {
                        if let Ok(entries) = fs::read_dir(parent) {
                            let mut siblings: Vec<PathBuf> = entries
                                .filter_map(|e| e.ok().map(|d| d.path()))
                                .filter(|p| {
                                    p.is_file() && FormatRegistry::is_supported_image_extension(p)
                                })
                                .collect();
                            siblings.sort_by(|a, b| {
                                natural_cmp(
                                    &a.file_name().unwrap_or_default().to_string_lossy(),
                                    &b.file_name().unwrap_or_default().to_string_lossy(),
                                )
                            });
                            if let Some(pos) = siblings.iter().position(|p| p == &path) {
                                self.current_index = pos;
                            }
                            self.directory_files = siblings;
                            self.image_thumbs.clear();
                            self.inflight_image_thumbs.clear();
                        }
                    }
                } else if let Some(pos) = self.directory_files.iter().position(|p| p == &path) {
                    self.current_index = pos;
                }

                let (generation, _token) = self.scheduler.next_navigation_epoch();
                self.base_frame = None;
                let engine_full = self.image_engine.clone();
                let path_full = path;
                Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || {
                            engine_full
                                .decode_file(&path_full)
                                .map_err(|e| e.to_string())
                        })
                        .await
                        .map_err(|e| e.to_string())?
                    },
                    move |frame| Message::FullImageDecoded { generation, frame },
                )
            }
        }
    }

    pub fn navigate_step(&mut self, delta: isize) -> Task<Message> {
        match self.content_type {
            ActiveContentType::Pdf => {
                let count = self.current_doc_page_count() as isize;
                if count == 0 {
                    return Task::none();
                }
                let step = if self.doc_layout_mode == DocumentLayoutMode::TwoPageSpread {
                    delta * 2
                } else {
                    delta
                };
                let next = (self.pdf_page_index as isize + step).clamp(0, count - 1) as usize;
                if next != self.pdf_page_index {
                    return self.jump_doc_to_page(next);
                }
                Task::none()
            }
            ActiveContentType::Cbz => {
                let count = self.current_doc_page_count() as isize;
                if count == 0 {
                    return Task::none();
                }
                let step = if self.doc_layout_mode == DocumentLayoutMode::TwoPageSpread {
                    delta * 2
                } else {
                    delta
                };
                let eff_delta = if self.doc_layout_mode == DocumentLayoutMode::ContinuousVertical {
                    step
                } else {
                    match self.cbz_direction {
                        ReadingDirection::LeftToRight => step,
                        ReadingDirection::RightToLeft => -step,
                    }
                };
                let next = (self.cbz_page_index as isize + eff_delta).clamp(0, count - 1) as usize;
                if next != self.cbz_page_index {
                    return self.jump_doc_to_page(next);
                }
                Task::none()
            }
            ActiveContentType::Image => {
                if self.directory_files.is_empty() {
                    return Task::none();
                }
                let len = self.directory_files.len() as isize;
                let next = (self.current_index as isize + delta).rem_euclid(len) as usize;
                self.current_index = next;
                self.record_current_reading_progress(false, true);
                let path = self.directory_files[next].clone();
                self.load_path_command(path)
            }
            ActiveContentType::None | ActiveContentType::Library => Task::none(),
        }
    }

    pub fn mark_chapter_indices_read(&mut self, indices: &[usize], completed: bool) {
        let Some(root) = self.library_root.clone() else {
            return;
        };
        if !self.anonymous_mode {
            self.tracker.ensure_tracked_folder(&root);
        }
        let ts = aether_core::tracking::current_unix_secs();
        let root_key = aether_core::LibraryTracker::canonical_folder_key(&root);
        for &idx in indices {
            if let Some(entry) = self.library_items.get_mut(idx) {
                let tot = entry.total_pages.unwrap_or(0);
                let pg = if completed && tot > 0 {
                    tot.saturating_sub(1)
                } else if !completed {
                    0
                } else {
                    entry.saved_page.unwrap_or(0)
                };
                entry.completed = completed;
                entry.saved_page = Some(pg);
                if completed {
                    entry.is_new = false;
                }
                if !self.anonymous_mode {
                    let ch_key = aether_core::LibraryTracker::chapter_key(&entry.path);
                    if let Some(folder) = self.tracker.folders.get_mut(&root_key) {
                        let ch = folder.chapters.entry(ch_key.clone()).or_default();
                        ch.completed = completed;
                        ch.page = pg;
                        if completed {
                            if tot > 0 {
                                ch.total_pages = tot;
                            }
                        } else {
                            ch.total_pages = 0;
                            if folder.last_chapter_key.as_deref() == Some(ch_key.as_str()) {
                                folder.last_chapter_key = None;
                                folder.last_chapter_title = None;
                                folder.last_page = 0;
                                folder.last_total_pages = 0;
                            }
                        }
                        ch.updated_at = ts;
                    }
                    if !completed {
                        self.config
                            .document_bookmarks
                            .remove(&entry.path.to_string_lossy().to_string());
                    }
                    if completed {
                        self.tracker.upsert_history_entry(
                            &root,
                            &entry.path,
                            pg,
                            tot,
                            true,
                            ts,
                            None,
                        );
                    }
                    aether_core::sync_chapter_progress_to_find(
                        &entry.path,
                        pg,
                        tot,
                        completed,
                        ts,
                    );
                }
            }
        }
        if !self.anonymous_mode {
            let _ = self.tracker.save();
            if !completed {
                let _ = self.config.save();
            }
        }
        self.recompute_filtered_library_indices();
        self.refresh_home_catalog();
    }

    pub fn compute_slide_delta(
        &self,
        from: &NavLocation,
        to: &NavLocation,
        is_back: bool,
    ) -> (f32, f32) {
        match (from, to) {
            (
                NavLocation::Home {
                    section: fs,
                    tab: ft,
                    ..
                },
                NavLocation::Home {
                    section: ts,
                    tab: tt,
                    ..
                },
            ) => {
                if fs != ts {
                    let dx = if Self::library_section_order(*ts) > Self::library_section_order(*fs) {
                        150.0
                    } else {
                        -150.0
                    };
                    (dx, 0.0)
                } else if ft != tt {
                    let dy = if Self::home_tab_order(*tt) > Self::home_tab_order(*ft) {
                        110.0
                    } else {
                        -110.0
                    };
                    (0.0, dy)
                } else {
                    (0.0, if is_back { -110.0 } else { 110.0 })
                }
            }
            (NavLocation::Home { .. }, NavLocation::Library(_))
            | (NavLocation::Home { .. }, NavLocation::File { .. })
            | (NavLocation::Library(_), NavLocation::File { .. }) => (180.0, 0.0),
            (NavLocation::Library(_), NavLocation::Home { .. })
            | (NavLocation::File { .. }, NavLocation::Home { .. })
            | (NavLocation::File { .. }, NavLocation::Library(_)) => (-180.0, 0.0),
            _ => (if is_back { -180.0 } else { 180.0 }, 0.0),
        }
    }

    pub fn current_nav_location(&self) -> Option<NavLocation> {
        match self.content_type {
            ActiveContentType::None => Some(NavLocation::Home {
                section: self.library_section,
                tab: self.home_tab,
                selected_root: self.home_selected_root.clone(),
            }),
            ActiveContentType::Library => self.library_root.clone().map(NavLocation::Library),
            ActiveContentType::Pdf => self.pdf_doc.as_ref().map(|d| NavLocation::File {
                folder: self.library_root.clone(),
                path: d.path.clone(),
            }),
            ActiveContentType::Cbz => self.cbz_doc.as_ref().map(|d| NavLocation::File {
                folder: self.library_root.clone(),
                path: d.archive_path.clone(),
            }),
            ActiveContentType::Image => self
                .active_frame
                .as_ref()
                .map(|f| NavLocation::File {
                    folder: self.library_root.clone(),
                    path: f.metadata.path.clone(),
                })
                .or_else(|| {
                    self.directory_files.get(self.current_index).map(|p| NavLocation::File {
                        folder: self.library_root.clone(),
                        path: p.clone(),
                    })
                }),
        }
    }

    pub fn push_nav_history(&mut self) {
        if self.is_replaying_nav {
            return;
        }
        if let Some(cur) = self.current_nav_location() {
            if self.nav_back_stack.last() != Some(&cur) {
                self.nav_back_stack.push(cur);
                while self.nav_back_stack.len() > 2 {
                    self.nav_back_stack.remove(0);
                }
            }
            self.nav_forward_stack.clear();
        }
    }

    pub fn schedule_home_bg_rebuild(&mut self) -> Task<Message> {
        self.home_bg_gen = self.home_bg_gen.wrapping_add(1);
        let generation = self.home_bg_gen;
        let Some(path) = self.config.home_bg_image_path.clone() else {
            self.home_bg_handle = None;
            return Task::none();
        };
        if !path.is_file() {
            self.home_bg_handle = None;
            return Task::none();
        }
        let crop = self.config.home_bg_crop;
        let blur = self.config.home_bg_blur;
        Task::perform(
            async move {
                tokio::task::spawn_blocking(move || {
                    aether_image::prepare_home_background_rgba(&path, crop, blur, 1600, 960)
                })
                .await
                .ok()
                .flatten()
            },
            move |opt| match opt {
                Some((width, height, rgba)) => Message::HomeBgReady {
                    generation,
                    width,
                    height,
                    rgba,
                },
                None => Message::HomeBgImageSelected(None),
            },
        )
    }

    pub fn apply_nav_location(&mut self, loc: NavLocation) -> Task<Message> {
        self.is_replaying_nav = true;
        let task = match loc {
            NavLocation::Home {
                section,
                tab,
                selected_root,
            } => {
                let sec_changed = self.library_section != section;
                self.library_section = section;
                self.home_tab = tab;
                self.home_selected_root = selected_root;
                if sec_changed {
                    self.refresh_home_catalog();
                }
                if self.content_type != ActiveContentType::None {
                    self.go_home()
                } else {
                    self.schedule_home_tracked_covers()
                }
            }
            NavLocation::Library(dir) => {
                if dir.is_dir() {
                    self.open_library_folder(&dir)
                } else {
                    self.go_home()
                }
            }
            NavLocation::File { folder, path } => {
                if path.exists() {
                    if let Some(f) = folder.filter(|d| d.is_dir()) {
                        let _ = self.open_library_folder(&f);
                    }
                    self.load_path_command(path)
                } else if let Some(f) = folder.filter(|d| d.is_dir()) {
                    self.open_library_folder(&f)
                } else {
                    self.go_home()
                }
            }
        };
        self.is_replaying_nav = false;
        task
    }

    pub fn start_manga_server(&mut self) -> Task<Message> {
        self.stop_manga_server();
        let port = self.config.manga_server_port.max(1024);
        let url = crate::server::lan_url(port);
        let (tx, rx) = tokio::sync::watch::channel(false);
        self.manga_server_shutdown = Some(tx);
        self.manga_server_running = true;
        self.manga_server_url = url.clone();
        self.manga_server_error = None;
        let url_ret = url.clone();
        Task::perform(
            async move { crate::server::run_embedded_server(port, rx).await },
            move |res| match res {
                Ok(()) => Message::MangaServerStatusChanged {
                    running: false,
                    url: url_ret.clone(),
                    error: None,
                },
                Err(err) => Message::MangaServerStatusChanged {
                    running: false,
                    url: url_ret.clone(),
                    error: Some(err),
                },
            },
        )
    }

    pub fn stop_manga_server(&mut self) {
        if let Some(tx) = self.manga_server_shutdown.take() {
            let _ = tx.send(true);
        }
        self.manga_server_running = false;
    }

    fn select_index(&mut self, idx: usize) -> Task<Message> {
        match self.content_type {
            ActiveContentType::Pdf | ActiveContentType::Cbz => self.jump_doc_to_page(idx),
            ActiveContentType::Image => {
                if idx < self.directory_files.len() {
                    self.current_index = idx;
                    self.record_current_reading_progress(false, true);
                    let path = self.directory_files[idx].clone();
                    return self.load_path_command(path);
                }
                Task::none()
            }
            ActiveContentType::None | ActiveContentType::Library => Task::none(),
        }
    }
}
