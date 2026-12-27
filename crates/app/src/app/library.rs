use super::messages::{
    ActiveContentType, LastReadingSession, LibraryEntry, LibraryFilterMode, LibraryItemKind,
    Message,
};
use super::AetherApp;
use crate::theme::HEADER_HEIGHT;
use crate::widgets::library_grid::LibraryGridMetrics;
use aether_archive::CbzDocument;
use aether_core::{
    extract_chapter_badge, natural_cmp, smart_chapter_cmp, AppConfig, AppMode, LibraryTracker,
};
use aether_image::{FormatRegistry, ImageCacheSystem, ImageEngine};
use aether_pdf::PdfDocumentHandle;
use bytes::Bytes;
use iced::Task;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

pub const COVER_THUMB_W: u32 = 280;

/// Scans a directory for `.cbz`, `.pdf`, and direct subdirectories containing images,
/// returning them naturally sorted (`ch 1`, `ch 2`, `ch 10`) with tracking progress attached.
pub fn scan_library_entries(
    dir: &Path,
    config: &AppConfig,
    tracker: &LibraryTracker,
) -> Vec<LibraryEntry> {
    let Ok(read_dir) = fs::read_dir(dir) else {
        return Vec::new();
    };

    let mut entries = Vec::new();
    for item in read_dir.filter_map(Result::ok) {
        let path = item.path();
        let file_name = item.file_name().to_string_lossy().to_string();
        if file_name.starts_with('.') {
            continue;
        }

        let (kind, title) = if path.is_dir() {
            if !folder_contains_supported_image(&path) {
                continue;
            }
            (LibraryItemKind::ImageFolder, file_name)
        } else if path.is_file() {
            let ext = path
                .extension()
                .and_then(|e| e.to_str())
                .map(|s| s.to_ascii_lowercase())
                .unwrap_or_default();
            if ext == "cbz" {
                let stem = path
                    .file_stem()
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or(file_name);
                (LibraryItemKind::Cbz, stem)
            } else if ext == "pdf" {
                let stem = path
                    .file_stem()
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or(file_name);
                (LibraryItemKind::Pdf, stem)
            } else {
                continue;
            }
        } else {
            continue;
        };

        let ch_prog = tracker.chapter_progress(dir, &path);
        let saved_page = ch_prog
            .map(|c| c.page)
            .or_else(|| config.get_bookmark(&path));
        let total_pages = ch_prog.and_then(|c| (c.total_pages > 0).then_some(c.total_pages));
        let completed = ch_prog.map(|c| c.completed).unwrap_or(false);

        entries.push(LibraryEntry {
            chapter_key: LibraryTracker::chapter_key(&path),
            chapter_badge: String::new(),
            path,
            title,
            kind,
            saved_page,
            total_pages,
            completed,
        });
    }

    entries.sort_by(|a, b| smart_chapter_cmp(&a.title, &b.title));
    for (idx, entry) in entries.iter_mut().enumerate() {
        entry.chapter_badge = extract_chapter_badge(&entry.title, idx + 1);
    }
    entries
}

fn folder_contains_supported_image(dir: &Path) -> bool {
    let Ok(rd) = fs::read_dir(dir) else {
        return false;
    };
    rd.filter_map(Result::ok).any(|e| {
        let p = e.path();
        p.is_file() && FormatRegistry::is_supported_image_extension(&p)
    })
}

fn first_image_in_folder(dir: &Path) -> Option<PathBuf> {
    let rd = fs::read_dir(dir).ok()?;
    let mut imgs: Vec<PathBuf> = rd
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.is_file() && FormatRegistry::is_supported_image_extension(p))
        .collect();
    imgs.sort_by(|a, b| {
        natural_cmp(
            &a.file_name().unwrap_or_default().to_string_lossy(),
            &b.file_name().unwrap_or_default().to_string_lossy(),
        )
    });
    imgs.into_iter().next()
}

/// Fast, disk-cached cover thumbnail decoder for library cards.
pub fn decode_library_cover_cached(
    path: &Path,
    kind: LibraryItemKind,
    engine: &ImageEngine,
) -> Option<(u32, u32, Bytes)> {
    match kind {
        LibraryItemKind::Cbz => {
            CbzDocument::decode_cover_thumbnail(path, COVER_THUMB_W, engine).ok()
        }
        LibraryItemKind::Pdf => {
            let key = ImageCacheSystem::compute_file_key(path);
            if let Some(hit) = engine.cache.get_or_load_disk_thumbnail(&key, COVER_THUMB_W) {
                return Some(hit);
            }
            let (w, h, rgba) = PdfDocumentHandle::open(path)
                .ok()
                .and_then(|d| d.render_thumbnail(0, COVER_THUMB_W).ok())?;
            engine
                .cache
                .store_disk_thumbnail(&key, COVER_THUMB_W, w, h, &rgba);
            Some((w, h, rgba))
        }
        LibraryItemKind::ImageFolder => {
            let first = first_image_in_folder(path)?;
            let key = ImageCacheSystem::compute_file_key(&first);
            if let Some(hit) = engine.cache.get_or_load_disk_thumbnail(&key, COVER_THUMB_W) {
                return Some(hit);
            }
            let (w, h, rgba) = engine.generate_thumbnail(&first, COVER_THUMB_W).ok()?;
            engine
                .cache
                .store_disk_thumbnail(&key, COVER_THUMB_W, w, h, &rgba);
            Some((w, h, rgba))
        }
    }
}

impl AetherApp {
    pub fn is_current_folder_tracked(&self) -> bool {
        self.library_root
            .as_ref()
            .map(|r| self.tracker.is_folder_tracked(r))
            .unwrap_or(false)
    }

    pub fn filtered_library_indices(&self) -> Vec<usize> {
        let filter_lower = self.library_filter.trim().to_lowercase();
        let tracked = self.is_current_folder_tracked();
        self.library_items
            .iter()
            .enumerate()
            .filter(|(_, e)| {
                let text_ok =
                    filter_lower.is_empty() || e.title.to_lowercase().contains(&filter_lower);
                let status_ok = if !tracked {
                    true
                } else {
                    match self.library_filter_mode {
                        LibraryFilterMode::All => true,
                        LibraryFilterMode::Unread => !e.completed,
                        LibraryFilterMode::Read => e.completed,
                    }
                };
                text_ok && status_ok
            })
            .map(|(i, _)| i)
            .collect()
    }

    pub fn library_grid_metrics(&self, filtered_count: usize) -> LibraryGridMetrics {
        let vp_w = self.library_vp_size.0.max(320.0);
        let vp_h = self.library_vp_size.1.max(200.0);
        LibraryGridMetrics::compute(vp_w, vp_h, filtered_count)
    }

    pub fn compute_library_autoscroll_y(&self, entry_index: usize) -> f64 {
        let filtered = self.filtered_library_indices();
        let pos = filtered
            .iter()
            .position(|&i| i == entry_index)
            .unwrap_or(0);
        let metrics = self.library_grid_metrics(filtered.len());
        metrics.center_scroll_y_for_item(pos)
    }

    pub fn tracked_resume_entry_index(&self) -> Option<usize> {
        if let Some(root) = &self.library_root {
            if let Some(folder) = self.tracker.get_folder(root) {
                if folder.tracked {
                    if let Some(key) = &folder.last_chapter_key {
                        if let Some(pos) =
                            self.library_items.iter().position(|e| &e.chapter_key == key)
                        {
                            return Some(pos);
                        }
                    }
                }
            }
        }
        None
    }

    pub fn active_library_highlight_index(&self) -> Option<usize> {
        self.current_library_index
            .or_else(|| {
                self.last_reading_session
                    .as_ref()
                    .and_then(|s| s.chapter_index)
            })
            .or_else(|| self.tracked_resume_entry_index())
    }

    pub fn refresh_library_progress(&mut self) {
        let Some(root) = self.library_root.clone() else {
            return;
        };
        for item in &mut self.library_items {
            let ch_prog = self.tracker.chapter_progress(&root, &item.path);
            item.saved_page = ch_prog
                .map(|c| c.page)
                .or_else(|| self.config.get_bookmark(&item.path));
            item.total_pages = ch_prog.and_then(|c| (c.total_pages > 0).then_some(c.total_pages));
            item.completed = ch_prog.map(|c| c.completed).unwrap_or(false);
        }
    }

    pub fn library_stats(&self) -> (usize, usize) {
        let Some(root) = &self.library_root else {
            return (0, self.library_items.len());
        };
        let paths: Vec<PathBuf> = self.library_items.iter().map(|e| e.path.clone()).collect();
        self.tracker.stats_for_entries(root, &paths)
    }

    pub fn record_current_reading_progress(&mut self, force_completed: bool, save_now: bool) {
        let Some(root) = self.library_root.clone() else {
            return;
        };
        if !self.tracker.is_folder_tracked(&root) {
            return;
        }
        let (entry_path, page, total_pages) = match self.content_type {
            ActiveContentType::Pdf => {
                let Some(pdf) = &self.pdf_doc else { return };
                (pdf.path.clone(), self.pdf_page_index, pdf.page_count())
            }
            ActiveContentType::Cbz => {
                let Some(cbz) = &self.cbz_doc else { return };
                (
                    cbz.archive_path.clone(),
                    self.cbz_page_index,
                    cbz.page_count(),
                )
            }
            ActiveContentType::Image => {
                let Some(idx) = self.current_library_index else {
                    return;
                };
                let Some(entry) = self.library_items.get(idx) else {
                    return;
                };
                if entry.kind != LibraryItemKind::ImageFolder {
                    return;
                }
                (
                    entry.path.clone(),
                    self.current_index,
                    self.directory_files.len(),
                )
            }
            _ => return,
        };

        let newly_completed =
            self.tracker
                .record_progress(&root, &entry_path, page, total_pages, force_completed);

        if let Some(item) = self
            .library_items
            .iter_mut()
            .find(|e| e.path == entry_path)
        {
            item.saved_page = Some(page);
            if total_pages > 0 {
                item.total_pages = Some(total_pages);
            }
            if newly_completed || force_completed || (total_pages > 0 && page + 1 >= total_pages) {
                item.completed = true;
            }
        }

        if save_now || newly_completed || self.last_tracker_save.elapsed().as_secs_f32() >= 1.5 {
            let _ = self.tracker.save();
            self.last_tracker_save = Instant::now();
        }
    }

    pub fn save_current_doc_zoom(&mut self, save_now: bool) {
        if !matches!(self.content_type, ActiveContentType::Pdf | ActiveContentType::Cbz) {
            return;
        }
        let z = self.doc_zoom.clamp(0.35, 4.5);
        if let Some(root) = self.library_root.clone() {
            if self.tracker.is_folder_tracked(&root) {
                self.tracker.set_folder_zoom(&root, z);
                if save_now || self.last_zoom_save.elapsed().as_secs_f32() >= 0.6 {
                    let _ = self.tracker.save();
                }
            }
            self.config.save_zoom(&root, z);
        } else if let Some(pdf) = &self.pdf_doc {
            self.config.save_zoom(&pdf.path, z);
        } else if let Some(cbz) = &self.cbz_doc {
            self.config.save_zoom(&cbz.archive_path, z);
        }
        if save_now || self.last_zoom_save.elapsed().as_secs_f32() >= 0.6 {
            let _ = self.config.save();
            self.last_zoom_save = Instant::now();
        }
    }

    pub fn restore_doc_zoom_for(&self, doc_path: &Path) -> f32 {
        if let Some(root) = &self.library_root {
            if let Some(z) = self.tracker.get_folder_zoom(root) {
                return z;
            }
            if let Some(z) = self.config.get_zoom(root) {
                return z;
            }
        }
        self.config.get_zoom(doc_path).unwrap_or(1.0)
    }

    pub fn go_home(&mut self) -> Task<Message> {
        if matches!(self.content_type, ActiveContentType::Pdf | ActiveContentType::Cbz) {
            self.save_current_doc_zoom(true);
            self.record_current_reading_progress(false, true);
        } else if self.content_type == ActiveContentType::Image {
            self.record_current_reading_progress(false, true);
        }
        self.reset_document_view_state();
        self.pdf_doc = None;
        self.cbz_doc = None;
        self.active_surface = None;
        self.base_surface = None;
        self.ocr_result = None;
        self.selected_ocr_words.clear();
        self.library_root = None;
        self.library_items.clear();
        self.current_library_index = None;
        self.last_reading_session = None;
        self.content_type = ActiveContentType::None;
        self.mode = AppMode::ImageViewer;
        self.config.show_sidebar = false;
        self.config.show_info_panel = false;
        self.top_bar_target = 1.0;
        self.top_bar_anim = 1.0;
        self.page_jump_editing = false;
        self.schedule_home_tracked_covers()
    }

    /// Loads cover thumbnails for every tracked manga/folder displayed on the Home screen.
    pub fn schedule_home_tracked_covers(&mut self) -> Task<Message> {
        let tracked = self.tracker.tracked_folders_sorted();
        let mut tasks = Vec::new();
        for folder in tracked {
            let folder_key = folder.folder_path.clone();
            if self.home_series_covers.contains_key(&folder_key)
                || !self.home_inflight_covers.insert(folder_key.clone())
            {
                continue;
            }
            let dir = PathBuf::from(&folder.folder_path);
            let preferred_key = folder.last_chapter_key.clone();
            let cfg = self.config.clone();
            let trk = self.tracker.clone();
            let sem = self.library_cover_semaphore.clone();
            let img_eng = self.image_engine.clone();

            tasks.push(Task::perform(
                async move {
                    let Ok(_permit) = sem.acquire_owned().await else {
                        return (folder_key, None);
                    };
                    let res = tokio::task::spawn_blocking(move || {
                        let entries = scan_library_entries(&dir, &cfg, &trk);
                        let chosen = preferred_key
                            .as_deref()
                            .and_then(|k| entries.iter().find(|e| e.chapter_key == k))
                            .or_else(|| entries.first())?;
                        decode_library_cover_cached(&chosen.path, chosen.kind, &img_eng)
                    })
                    .await
                    .ok()
                    .flatten();
                    (folder_key, res)
                },
                |(folder_key, opt)| match opt {
                    Some((width, height, rgba)) => Message::HomeSeriesCoverReady {
                        folder_key,
                        width,
                        height,
                        rgba,
                    },
                    None => Message::HomeSeriesCoverFailed(folder_key),
                },
            ));
        }
        if tasks.is_empty() {
            Task::none()
        } else {
            Task::batch(tasks)
        }
    }

    pub fn discover_sibling_chapters(&mut self, active_path: &Path) {
        let Some(parent) = active_path.parent() else {
            return;
        };
        let entries = scan_library_entries(parent, &self.config, &self.tracker);
        if entries.is_empty() {
            self.library_root = None;
            self.library_items.clear();
            self.current_library_index = None;
            return;
        }
        if self.tracker.is_folder_tracked(parent) {
            self.tracker.set_folder_total_chapters(parent, entries.len());
        }
        self.current_library_index = entries.iter().position(|e| e.path == active_path);
        self.library_root = Some(parent.to_path_buf());
        self.library_items = entries;
    }

    pub fn open_library_folder(&mut self, dir: &Path) -> Task<Message> {
        let items = scan_library_entries(dir, &self.config, &self.tracker);
        if items.is_empty() {
            return Task::none();
        }
        self.reset_document_view_state();
        self.pdf_doc = None;
        self.cbz_doc = None;
        self.ocr_result = None;
        self.selected_ocr_words.clear();
        self.directory_files.clear();
        self.active_surface = None;
        self.base_surface = None;
        self.library_root = Some(dir.to_path_buf());
        if self.tracker.is_folder_tracked(dir) {
            self.tracker.set_folder_total_chapters(dir, items.len());
            let _ = self.tracker.save();
        }
        self.library_items = items;
        self.current_library_index = None;
        self.last_reading_session = None;
        self.library_filter.clear();
        self.library_filter_mode = LibraryFilterMode::All;
        self.library_wheel_target_y = None;
        self.content_type = ActiveContentType::Library;
        self.mode = AppMode::ImageViewer;
        self.config.show_sidebar = false;
        self.config.show_info_panel = false;
        self.top_bar_target = 1.0;
        self.top_bar_anim = 1.0;
        self.page_jump_editing = false;
        self.library_vp_size = (
            self.window_width.max(320.0),
            (self.window_height - HEADER_HEIGHT - 124.0).max(200.0),
        );

        let autoscroll_idx = self.tracked_resume_entry_index();
        self.library_pending_autoscroll = autoscroll_idx;
        self.library_scroll_y = autoscroll_idx
            .map(|i| self.compute_library_autoscroll_y(i))
            .unwrap_or(0.0);

        self.schedule_library_covers_for_visible()
    }

    /// Schedules disk-cached cover thumbnails ONLY for the currently visible grid window (+1 row buffer).
    pub fn schedule_library_covers_for_visible(&mut self) -> Task<Message> {
        let filtered = self.filtered_library_indices();
        if filtered.is_empty() {
            return Task::none();
        }
        let metrics = self.library_grid_metrics(filtered.len());
        let Some((start, end)) = metrics.visible_item_range(self.library_scroll_y) else {
            return Task::none();
        };

        let mut tasks = Vec::new();
        for pos in start..=end {
            let Some(&entry_idx) = filtered.get(pos) else {
                continue;
            };
            let Some(entry) = self.library_items.get(entry_idx) else {
                continue;
            };
            if self.library_covers.contains(&entry.path)
                || !self.library_inflight_covers.insert(entry.path.clone())
            {
                continue;
            }
            let path = entry.path.clone();
            let kind = entry.kind;
            let sem = self.library_cover_semaphore.clone();
            let img_eng = self.image_engine.clone();

            tasks.push(Task::perform(
                async move {
                    let Ok(_permit) = sem.acquire_owned().await else {
                        return (path, None);
                    };
                    let p_clone = path.clone();
                    let res = tokio::task::spawn_blocking(move || {
                        decode_library_cover_cached(&p_clone, kind, &img_eng)
                    })
                    .await
                    .ok()
                    .flatten();
                    (path, res)
                },
                |(path, opt)| match opt {
                    Some((width, height, rgba)) => Message::LibraryCoverReady {
                        path,
                        width,
                        height,
                        rgba,
                    },
                    None => Message::LibraryCoverFailed(path),
                },
            ));
        }

        if tasks.is_empty() {
            Task::none()
        } else {
            Task::batch(tasks)
        }
    }

    pub fn open_library_index(&mut self, idx: usize) -> Task<Message> {
        let Some(entry) = self.library_items.get(idx).cloned() else {
            return Task::none();
        };
        self.current_library_index = Some(idx);
        self.top_bar_target = 0.0;
        self.top_bar_anim = 0.0;
        self.page_jump_editing = false;
        match entry.kind {
            LibraryItemKind::Cbz | LibraryItemKind::Pdf => self.load_path_command(entry.path),
            LibraryItemKind::ImageFolder => {
                self.open_loose_images_in_folder_at(&entry.path, entry.saved_page)
            }
        }
    }

    pub fn return_to_library(&mut self) -> Task<Message> {
        if let Some(_root) = self.library_root.clone() {
            // Capture exact reading session & zoom BEFORE clearing document/image state so Back/Resume works!
            self.save_current_doc_zoom(true);
            self.record_current_reading_progress(false, true);
            self.last_reading_session = match self.content_type {
                ActiveContentType::Pdf => self.pdf_doc.as_ref().map(|pdf| LastReadingSession {
                    chapter_index: self.current_library_index,
                    path: pdf.path.clone(),
                    title: self
                        .current_chapter_entry()
                        .map(|e| e.title.clone())
                        .unwrap_or_else(|| pdf.title.clone()),
                    page_index: self.pdf_page_index,
                    total_pages: pdf.page_count(),
                }),
                ActiveContentType::Cbz => self.cbz_doc.as_ref().map(|cbz| LastReadingSession {
                    chapter_index: self.current_library_index,
                    path: cbz.archive_path.clone(),
                    title: self
                        .current_chapter_entry()
                        .map(|e| e.title.clone())
                        .unwrap_or_else(|| {
                            cbz.archive_path
                                .file_stem()
                                .map(|s| s.to_string_lossy().to_string())
                                .unwrap_or_else(|| "Chapter".into())
                        }),
                    page_index: self.cbz_page_index,
                    total_pages: cbz.page_count(),
                }),
                ActiveContentType::Image => self.current_chapter_entry().map(|e| LastReadingSession {
                    chapter_index: self.current_library_index,
                    path: e.path.clone(),
                    title: e.title.clone(),
                    page_index: self.current_index,
                    total_pages: self.directory_files.len(),
                }),
                _ => self.last_reading_session.clone(),
            };

            let focus_idx = self.active_library_highlight_index();
            self.refresh_library_progress();
            self.reset_document_view_state();
            self.pdf_doc = None;
            self.cbz_doc = None;
            self.active_surface = None;
            self.base_surface = None;
            self.ocr_result = None;
            self.selected_ocr_words.clear();
            self.library_wheel_target_y = None;
            self.page_jump_editing = false;
            self.content_type = ActiveContentType::Library;
            self.mode = AppMode::ImageViewer;
            self.config.show_sidebar = false;
            self.config.show_info_panel = false;
            self.top_bar_target = 1.0;
            self.top_bar_anim = 1.0;
            self.library_vp_size = (
                self.window_width.max(320.0),
                (self.window_height - HEADER_HEIGHT - 124.0).max(200.0),
            );
            self.library_pending_autoscroll = focus_idx;
            if let Some(idx) = focus_idx {
                self.library_scroll_y = self.compute_library_autoscroll_y(idx);
            }
            return self.schedule_library_covers_for_visible();
        }
        Task::none()
    }

    pub fn resume_reading(&mut self) -> Task<Message> {
        // Priority 1: active in-memory reading session
        if let Some(session) = self.last_reading_session.clone() {
            if let Some(idx) = session
                .chapter_index
                .filter(|&i| i < self.library_items.len())
                .or_else(|| self.library_items.iter().position(|e| e.path == session.path))
            {
                let entry = self.library_items[idx].clone();
                if entry.kind == LibraryItemKind::ImageFolder {
                    self.current_library_index = Some(idx);
                    self.top_bar_target = 0.0;
                    self.top_bar_anim = 0.0;
                    self.page_jump_editing = false;
                    return self.open_loose_images_in_folder_at(&entry.path, Some(session.page_index));
                }
                return self.open_library_index(idx);
            }
            if session.path.exists() {
                return self.load_path_command(session.path);
            }
        }
        // Priority 2: tracked folder's last chapter
        if let Some(idx) = self.tracked_resume_entry_index() {
            return self.open_library_index(idx);
        }
        // Priority 3: first unread chapter, or chapter 0
        if let Some(idx) = self.library_items.iter().position(|e| !e.completed) {
            return self.open_library_index(idx);
        }
        if !self.library_items.is_empty() {
            return self.open_library_index(0);
        }
        Task::none()
    }

    pub fn prev_chapter_entry(&self) -> Option<&LibraryEntry> {
        let cur = self.current_library_index?;
        cur.checked_sub(1).and_then(|i| self.library_items.get(i))
    }

    pub fn next_chapter_entry(&self) -> Option<&LibraryEntry> {
        let cur = self.current_library_index?;
        self.library_items.get(cur + 1)
    }

    pub fn current_chapter_entry(&self) -> Option<&LibraryEntry> {
        let cur = self.current_library_index?;
        self.library_items.get(cur)
    }

    pub fn open_loose_images_in_folder(&mut self, dir: &Path) -> Task<Message> {
        self.open_loose_images_in_folder_at(dir, None)
    }

    pub fn open_loose_images_in_folder_at(
        &mut self,
        dir: &Path,
        start_page: Option<usize>,
    ) -> Task<Message> {
        let Ok(entries) = fs::read_dir(dir) else {
            return Task::none();
        };
        let mut files: Vec<PathBuf> = entries
            .filter_map(|e| e.ok().map(|d| d.path()))
            .filter(|p| p.is_file() && FormatRegistry::is_supported_image_extension(p))
            .collect();

        files.sort_by(|a, b| {
            natural_cmp(
                &a.file_name().unwrap_or_default().to_string_lossy(),
                &b.file_name().unwrap_or_default().to_string_lossy(),
            )
        });

        if !files.is_empty() {
            let start_idx = start_page.unwrap_or(0).min(files.len() - 1);
            let target = files[start_idx].clone();
            self.directory_files = files;
            self.current_index = start_idx;
            self.image_thumbs.clear();
            self.inflight_image_thumbs.clear();
            return self.load_path_command(target);
        }
        Task::none()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scans_and_naturally_sorts_mixed_chapters() {
        let tmp = std::env::temp_dir().join(format!("aether_lib_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(tmp.join("Chapter 10")).unwrap();
        fs::write(tmp.join("Chapter 10/01.jpg"), b"").unwrap();
        fs::write(tmp.join("Chapter 2.cbz"), b"").unwrap();
        fs::write(tmp.join("Chapter 1.pdf"), b"").unwrap();

        let cfg = AppConfig::default();
        let tracker = LibraryTracker::default();
        let items = scan_library_entries(&tmp, &cfg, &tracker);
        let names: Vec<&str> = items.iter().map(|i| i.title.as_str()).collect();
        assert_eq!(names, vec!["Chapter 1", "Chapter 2", "Chapter 10"]);
        assert_eq!(items[0].kind, LibraryItemKind::Pdf);
        assert_eq!(items[1].kind, LibraryItemKind::Cbz);
        assert_eq!(items[2].kind, LibraryItemKind::ImageFolder);

        let _ = fs::remove_dir_all(&tmp);
    }
}
