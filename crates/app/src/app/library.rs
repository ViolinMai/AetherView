use super::messages::{
    ActiveContentType, LastReadingSession, LibraryEntry, LibraryFilterMode, LibraryItemKind,
    LibrarySection, MangaWorkSummary, Message, NewChapterBatch, NextUpItem,
};
use super::AetherApp;
use crate::theme::HEADER_HEIGHT;
use crate::widgets::library_grid::LibraryGridMetrics;
use aether_archive::CbzDocument;
use aether_core::{
    extract_chapter_badge, is_under_manga_root, load_find_manga_config,
    merge_find_progress_into_tracker, natural_cmp, smart_chapter_cmp,
    sync_chapter_progress_to_find, AppConfig, AppMode, LibraryTracker,
};
use aether_image::{FormatRegistry, ImageCacheSystem, ImageEngine};
use aether_pdf::PdfDocumentHandle;
use bytes::Bytes;
use iced::Task;
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

pub const COVER_THUMB_W: u32 = 280;

/// Scans a directory for `.cbz`, `.pdf`, and direct subdirectories containing images,
/// returning them naturally sorted (`ch 1`, `ch 2`, `ch 10`) with tracking progress attached.
/// Looks up `tracker.get_folder(dir)` once outside the loop (eliminating N `canonicalize` syscalls).
pub fn scan_library_entries(
    dir: &Path,
    config: &AppConfig,
    tracker: &LibraryTracker,
) -> Vec<LibraryEntry> {
    let Ok(read_dir) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let tracked_folder = tracker.get_folder(dir);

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

        let file_meta = item.metadata().ok();
        let file_size_bytes = file_meta.as_ref().map(|m| m.len()).unwrap_or(0);
        let newest_ts = file_meta
            .as_ref()
            .map(|m| {
                let mt = m
                    .modified()
                    .ok()
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .map(|d| d.as_secs())
                    .unwrap_or(0);
                let ct = m
                    .created()
                    .ok()
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .map(|d| d.as_secs())
                    .unwrap_or(0);
                mt.max(ct)
            })
            .unwrap_or(0);
        let now_secs = aether_core::tracking::current_unix_secs();
        let ch_key = LibraryTracker::chapter_key(&path);
        let ch_prog = tracked_folder.and_then(|f| f.chapters.get(&ch_key));
        let saved_page = ch_prog
            .map(|c| c.page)
            .or_else(|| config.get_bookmark(&path));
        let total_pages = ch_prog.and_then(|c| (c.total_pages > 0).then_some(c.total_pages));
        let completed = ch_prog.map(|c| c.completed).unwrap_or(false);
        let is_new = !completed && newest_ts > 0 && now_secs.saturating_sub(newest_ts) <= 7 * 86_400;

        entries.push(LibraryEntry {
            chapter_key: ch_key,
            chapter_badge: String::new(),
            path,
            title,
            kind,
            file_size_bytes,
            saved_page,
            total_pages,
            completed,
            is_new,
            is_favorite: false,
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

fn folder_contains_manga_entries(dir: &Path) -> bool {
    let Ok(rd) = fs::read_dir(dir) else {
        return false;
    };
    rd.filter_map(Result::ok).any(|e| {
        let p = e.path();
        if p.is_file() {
            matches!(
                p.extension()
                    .and_then(|x| x.to_str())
                    .map(|s| s.to_ascii_lowercase())
                    .as_deref(),
                Some("cbz") | Some("pdf")
            )
        } else {
            false
        }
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

fn local_poster_image_in_folder(dir: &Path) -> Option<PathBuf> {
    for name in [
        "poster.jpg",
        "poster.png",
        "poster.webp",
        "cover.jpg",
        "cover.png",
        "cover.webp",
        "folder.jpg",
        "folder.png",
        "folder.webp",
    ] {
        let p = dir.join(name);
        if p.is_file() {
            return Some(p);
        }
    }
    None
}

pub fn library_item_kind_for_path(path: &Path) -> Option<LibraryItemKind> {
    if path.is_dir() {
        Some(LibraryItemKind::ImageFolder)
    } else {
        match path
            .extension()
            .and_then(|e| e.to_str())
            .map(|s| s.to_ascii_lowercase())
            .as_deref()
        {
            Some("cbz") => Some(LibraryItemKind::Cbz),
            Some("pdf") => Some(LibraryItemKind::Pdf),
            _ => None,
        }
    }
}

/// Fast, RAM+QOI disk-cached cover thumbnail decoder for chapter cards.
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
            let (w, h, rgba) = PdfDocumentHandle::render_cover_thumbnail_fast(path, COVER_THUMB_W).ok()?;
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
            let dyn_img = image::open(&first).ok()?;
            let thumb = dyn_img
                .resize(COVER_THUMB_W, COVER_THUMB_W * 2, image::imageops::FilterType::Triangle)
                .to_rgba8();
            let (w, h) = thumb.dimensions();
            let rgba = Bytes::from(thumb.into_raw());
            engine
                .cache
                .store_disk_thumbnail(&key, COVER_THUMB_W, w, h, &rgba);
            Some((w, h, rgba))
        }
    }
}

pub fn ensure_history_thumb_jpeg(
    chapter_path: &Path,
    kind: LibraryItemKind,
    engine: &ImageEngine,
) -> Option<String> {
    use sha2::{Digest, Sha256};
    let dir = LibraryTracker::history_thumbs_dir();
    let _ = fs::create_dir_all(&dir);
    let mut hasher = Sha256::new();
    hasher.update(chapter_path.to_string_lossy().as_bytes());
    let hex = format!("{:x}", hasher.finalize());
    let fname = format!("{}.jpg", &hex[..16]);
    let out_path = dir.join(&fname);
    if out_path.is_file() {
        return Some(fname);
    }
    let (sw, sh, raw) = decode_library_cover_cached(chapter_path, kind, engine)?;
    let (_, _, prepared) =
        aether_image::prepare_card_cover_rgba(sw, sh, &raw, 180, 256, 14.0, false, [20, 20, 22]);
    let img_buf = image::RgbaImage::from_raw(180, 256, prepared.to_vec())?;
    let rgb = image::DynamicImage::ImageRgba8(img_buf).to_rgb8();
    let mut file = fs::File::create(&out_path).ok()?;
    let mut enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut file, 78);
    enc.encode_image(&rgb).ok()?;
    Some(fname)
}

pub fn decode_history_thumb_file(thumb_file: &str) -> Option<(u32, u32, Bytes)> {
    if thumb_file.contains('/') || thumb_file.contains('\\') || thumb_file.contains("..") {
        return None;
    }
    let path = LibraryTracker::history_thumbs_dir().join(thumb_file);
    let img = image::open(path).ok()?.to_rgba8();
    let (w, h) = img.dimensions();
    let (_, _, prepared) =
        aether_image::prepare_card_cover_rgba(w, h, img.as_raw(), 172, 248, 18.0, false, [20, 20, 22]);
    Some((172, 248, prepared))
}
/// Decodes a manga work poster:
/// 1) Custom poster registered in Find (`manga_custom_posters`)
/// 2) Local `poster/cover/folder.(jpg|png|webp)` inside the work folder
/// 3) First page of the **first** chapter in the work folder!
pub fn decode_manga_poster_cached(
    work_dir: &Path,
    custom_poster: Option<&Path>,
    entries: &[LibraryEntry],
    engine: &ImageEngine,
) -> Option<(u32, u32, Bytes)> {
    let poster_file = custom_poster
        .filter(|p| p.is_file())
        .map(Path::to_path_buf)
        .or_else(|| local_poster_image_in_folder(work_dir));

    if let Some(img_path) = poster_file {
        let key = ImageCacheSystem::compute_file_key(&img_path);
        if let Some(hit) = engine.cache.get_or_load_disk_thumbnail(&key, COVER_THUMB_W) {
            return Some(hit);
        }
        if let Ok(dyn_img) = image::open(&img_path) {
            let thumb = dyn_img
                .resize(COVER_THUMB_W, COVER_THUMB_W * 2, image::imageops::FilterType::Triangle)
                .to_rgba8();
            let (w, h) = thumb.dimensions();
            let rgba = Bytes::from(thumb.into_raw());
            engine
                .cache
                .store_disk_thumbnail(&key, COVER_THUMB_W, w, h, &rgba);
            return Some((w, h, rgba));
        }
    }

    let first_chapter = entries.first()?;
    decode_library_cover_cached(&first_chapter.path, first_chapter.kind, engine)
}

impl AetherApp {
    pub fn all_manga_roots(&self) -> Vec<PathBuf> {
        let mut out = Vec::new();
        for r in self
            .find_manga_roots
            .iter()
            .chain(self.config.manga_root_folders.iter())
        {
            let canon = fs::canonicalize(r).unwrap_or_else(|_| r.clone());
            if canon.is_dir() && !out.contains(&canon) {
                out.push(canon);
            }
        }
        out
    }

    pub fn all_novel_roots(&self) -> Vec<PathBuf> {
        let mut out = Vec::new();
        for r in &self.config.novel_root_folders {
            let canon = fs::canonicalize(r).unwrap_or_else(|_| r.clone());
            if canon.is_dir() && !out.contains(&canon) {
                out.push(canon);
            }
        }
        out
    }

    pub fn active_section_roots(&self) -> Vec<PathBuf> {
        match self.library_section {
            LibrarySection::Manga => self.all_manga_roots(),
            LibrarySection::Novels => self.all_novel_roots(),
        }
    }

    pub fn all_tracked_roots(&self) -> Vec<PathBuf> {
        let mut out = self.all_manga_roots();
        for r in self.all_novel_roots() {
            if !out.contains(&r) {
                out.push(r);
            }
        }
        out
    }

    pub fn is_path_under_novel_roots(&self, dir: &Path) -> bool {
        let roots = self.all_novel_roots();
        is_under_manga_root(dir, &roots)
    }

    pub fn is_path_under_manga_roots(&self, dir: &Path) -> bool {
        let roots = self.all_tracked_roots();
        is_under_manga_root(dir, &roots)
    }

    pub fn reload_find_sync_and_catalog(&mut self) {
        let find_cfg = load_find_manga_config();
        self.find_manga_roots = find_cfg.manga_roots;
        self.find_custom_posters = find_cfg.custom_posters;
        let (favs, hid) = aether_core::load_find_favorites_and_hidden();
        self.find_favorites = favs;
        self.find_hidden = hid;
        let roots = self.all_tracked_roots();
        if merge_find_progress_into_tracker(&mut self.tracker, &roots) {
            let _ = self.tracker.save();
        }
        self.refresh_home_catalog();
    }

    pub fn refresh_home_catalog(&mut self) {
        let mut seen = HashSet::new();
        let mut catalog = Vec::new();
        let roots = self.active_section_roots();

        // 1. Discover all series folders under Find + AetherView manga roots
        for root in &roots {
            let root_label = root
                .file_name()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_else(|| root.to_string_lossy().to_string());
            let Ok(rd) = fs::read_dir(root) else {
                continue;
            };
            for item in rd.filter_map(Result::ok) {
                let p = item.path();
                if !p.is_dir() {
                    continue;
                }
                let name = item.file_name().to_string_lossy().to_string();
                if name.starts_with('.') {
                    continue;
                }
                if !folder_contains_manga_entries(&p) && !folder_contains_supported_image(&p) {
                    continue;
                }
                let key = LibraryTracker::canonical_folder_key(&p);
                if self.find_hidden.contains(&key) {
                    continue;
                }
                if !seen.insert(key.clone()) {
                    continue;
                }
                let tf = self.tracker.folders.get(&key);
                let completed_count = tf
                    .map(|f| f.chapters.values().filter(|c| c.completed).count())
                    .unwrap_or(0);
                let total_chapters = tf
                    .map(|f| f.cached_total_chapters.max(f.chapters.len()))
                    .unwrap_or(0);
                let has_in_progress = tf
                    .map(|f| {
                        f.chapters
                            .values()
                            .any(|c| !c.completed && (c.page > 0 || c.total_pages > 0))
                    })
                    .unwrap_or(false);
                let is_favorite = self.find_favorites.contains(&key);
                let custom_poster = self.find_custom_posters.get(&key).cloned();

                catalog.push(MangaWorkSummary {
                    folder_path: p,
                    folder_key: key,
                    display_name: tf
                        .map(|f| f.display_name.clone())
                        .filter(|s| !s.is_empty())
                        .unwrap_or(name),
                    root_label: root_label.clone(),
                    pinned: tf.map(|f| f.pinned).unwrap_or(false),
                    completed_count,
                    total_chapters,
                    updated_at: tf.map(|f| f.updated_at).unwrap_or(0),
                    has_in_progress,
                    is_favorite,
                    custom_poster,
                });
            }
        }

        catalog.sort_by(|a, b| {
            b.pinned
                .cmp(&a.pinned)
                .then_with(|| b.updated_at.cmp(&a.updated_at))
                .then_with(|| natural_cmp(&a.display_name, &b.display_name))
        });

        // Compute dynamic Next Up items ONLY for manga works that have >=1 finished chapter
        // and no currently in-progress chapter.
        let in_progress_keys: HashSet<String> = self
            .tracker
            .in_progress_resume_items_in_roots(&roots)
            .into_iter()
            .map(|r| LibraryTracker::canonical_folder_key(Path::new(&r.folder_path)))
            .collect();

        let mut next_up = Vec::new();
        for work in &catalog {
            if in_progress_keys.contains(&work.folder_key) || work.completed_count == 0 {
                continue;
            }
            let Some(tf) = self.tracker.folders.get(&work.folder_key) else {
                continue;
            };
            let entries = scan_library_entries(&work.folder_path, &self.config, &self.tracker);
            if entries.is_empty() {
                continue;
            }
            let last_done_idx = entries.iter().rposition(|e| e.completed);
            let last_done_ts = tf
                .chapters
                .values()
                .filter(|c| c.completed)
                .map(|c| c.updated_at)
                .max()
                .unwrap_or(tf.updated_at);
            let last_done_title = last_done_idx
                .and_then(|i| entries.get(i))
                .map(|e| e.title.clone())
                .unwrap_or_default();

            let next_entry = last_done_idx
                .and_then(|i| entries.iter().skip(i + 1).find(|e| !e.completed))
                .or_else(|| entries.iter().find(|e| !e.completed));

            if let Some(ne) = next_entry {
                next_up.push(NextUpItem {
                    folder_path: work.folder_path.clone(),
                    folder_name: work.display_name.clone(),
                    chapter_path: ne.path.clone(),
                    chapter_title: ne.title.clone(),
                    last_finished_title: last_done_title,
                    updated_at: last_done_ts,
                });
            }
        }
        next_up.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));

        // Compute New Chapters (Find's exact 7-day window per series, excluding hidden & read-all)
        let now_secs = aether_core::tracking::current_unix_secs();
        let window_secs = 7 * 86_400;
        let mut new_batches = Vec::new();
        for work in &catalog {
            let entries = scan_library_entries(&work.folder_path, &self.config, &self.tracker);
            let mut fresh: Vec<(u64, &LibraryEntry)> = Vec::new();
            for e in &entries {
                let canon_e = fs::canonicalize(&e.path)
                    .unwrap_or_else(|_| e.path.clone())
                    .to_string_lossy()
                    .to_string();
                if self.find_hidden.contains(&canon_e) {
                    continue;
                }
                let ts = fs::metadata(&e.path)
                    .ok()
                    .map(|m| {
                        let mt = m
                            .modified()
                            .ok()
                            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                            .map(|d| d.as_secs())
                            .unwrap_or(0);
                        let ct = m
                            .created()
                            .ok()
                            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                            .map(|d| d.as_secs())
                            .unwrap_or(0);
                        mt.max(ct)
                    })
                    .unwrap_or(0);
                if ts > 0 && now_secs.saturating_sub(ts) <= window_secs {
                    fresh.push((ts, e));
                }
            }
            if fresh.is_empty() {
                continue;
            }
            fresh.sort_by(|a, b| b.0.cmp(&a.0));
            let newest_ts = fresh[0].0;
            let latest_entry = fresh[0].1;
            let all_read = fresh.iter().all(|(_, e)| e.completed);
            if all_read {
                continue;
            }
            let badge = if fresh.len() == 1 {
                format!("{} Added", latest_entry.chapter_badge)
            } else {
                format!("{} New", fresh.len())
            };
            let headline = if fresh.len() == 1 {
                latest_entry.title.clone()
            } else {
                format!("{} New Chapters", fresh.len())
            };
            new_batches.push(NewChapterBatch {
                folder_path: work.folder_path.clone(),
                folder_name: work.display_name.clone(),
                latest_chapter_path: latest_entry.path.clone(),
                badge,
                headline,
                newest_ts,
            });
        }
        new_batches.sort_by(|a, b| b.newest_ts.cmp(&a.newest_ts));

        self.home_catalog = catalog;
        self.home_next_up = next_up;
        self.home_new_chapters = new_batches;

        // Prune stale series covers so switching sections / hiding series frees RAM immediately.
        let valid_keys: HashSet<&str> = self
            .home_catalog
            .iter()
            .map(|w| w.folder_key.as_str())
            .collect();
        self.home_series_covers
            .retain(|k, _| valid_keys.contains(k.as_str()));
        self.home_series_covers.shrink_to_fit();
    }

    pub fn is_current_folder_tracked(&self) -> bool {
        self.library_root
            .as_ref()
            .map(|r| self.tracker.is_folder_tracked(r))
            .unwrap_or(false)
    }

    pub fn is_current_folder_pinned(&self) -> bool {
        self.library_root
            .as_ref()
            .map(|r| self.tracker.is_folder_pinned(r))
            .unwrap_or(false)
    }

    pub fn recompute_filtered_library_indices(&mut self) {
        let filter_lower = self.library_filter.trim().to_lowercase();
        let tracked = self.is_current_folder_tracked();
        let mode = self.library_filter_mode;
        self.cached_filtered_library_indices = self
            .library_items
            .iter()
            .enumerate()
            .filter(|(_, e)| {
                let canon_e = fs::canonicalize(&e.path)
                    .unwrap_or_else(|_| e.path.clone())
                    .to_string_lossy()
                    .to_string();
                if self.find_hidden.contains(&canon_e) {
                    return false;
                }
                let text_ok =
                    filter_lower.is_empty() || e.title.to_lowercase().contains(&filter_lower);
                let status_ok = if !tracked {
                    true
                } else {
                    match mode {
                        LibraryFilterMode::All => true,
                        LibraryFilterMode::Unread => !e.completed,
                        LibraryFilterMode::Read => e.completed,
                    }
                };
                text_ok && status_ok
            })
            .map(|(i, _)| i)
            .collect();
        self.last_scheduled_lib_range = None;
    }

    pub fn filtered_library_indices(&self) -> &[usize] {
        &self.cached_filtered_library_indices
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
        let tracked_folder = self.tracker.get_folder(&root);
        for item in &mut self.library_items {
            let ch_prog = tracked_folder.and_then(|f| f.chapters.get(&item.chapter_key));
            item.saved_page = ch_prog
                .map(|c| c.page)
                .or_else(|| self.config.get_bookmark(&item.path));
            item.total_pages = ch_prog.and_then(|c| (c.total_pages > 0).then_some(c.total_pages));
            item.completed = ch_prog.map(|c| c.completed).unwrap_or(false);
            let canon_e = fs::canonicalize(&item.path)
                .unwrap_or_else(|_| item.path.clone())
                .to_string_lossy()
                .to_string();
            item.is_favorite = self.find_favorites.contains(&canon_e);
        }
        self.recompute_filtered_library_indices();
    }

    pub fn library_stats(&self) -> (usize, usize) {
        let Some(root) = &self.library_root else {
            return (0, self.library_items.len());
        };
        let total = self.library_items.len();
        let Some(folder) = self.tracker.get_folder(root) else {
            return (0, total);
        };
        let completed = self
            .library_items
            .iter()
            .filter(|e| {
                folder
                    .chapters
                    .get(&e.chapter_key)
                    .map(|c| c.completed)
                    .unwrap_or(false)
            })
            .count();
        (completed, total)
    }

    pub fn record_current_reading_progress(&mut self, force_completed: bool, save_now: bool) {
        if self.anonymous_mode {
            return;
        }
        let Some(root) = self.library_root.clone() else {
            return;
        };
        if !self.is_path_under_manga_roots(&root) {
            return;
        }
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

        let mut is_completed = force_completed || (total_pages > 0 && page + 1 >= total_pages);
        let mut updated_at = aether_core::tracking::current_unix_secs();
        if let Some(ch) = self.tracker.chapter_progress(&root, &entry_path) {
            is_completed = ch.completed;
            updated_at = ch.updated_at;
        }

        if let Some(item) = self
            .library_items
            .iter_mut()
            .find(|e| e.path == entry_path)
        {
            item.saved_page = Some(page);
            if total_pages > 0 {
                item.total_pages = Some(total_pages);
            }
            if newly_completed || is_completed {
                item.completed = true;
            }
        }

        if save_now || newly_completed || self.last_tracker_save.elapsed().as_secs_f32() >= 1.5 {
            let _ = self.tracker.save();
            if matches!(self.content_type, ActiveContentType::Pdf | ActiveContentType::Cbz) {
                sync_chapter_progress_to_find(
                    &entry_path,
                    page,
                    total_pages,
                    is_completed,
                    updated_at,
                );
            }
            self.last_tracker_save = Instant::now();
        }
    }

    pub fn save_current_doc_zoom(&mut self, save_now: bool) {
        if self.anonymous_mode {
            return;
        }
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
        self.active_frame = None;
        self.base_frame = None;
        self.active_surface = None;
        self.base_surface = None;
        self.ocr_result = None;
        self.selected_ocr_words.clear();
        self.image_thumbs.clear();
        self.image_thumbs.shrink_to_fit();
        self.inflight_image_thumbs.clear();
        self.library_covers.clear();
        self.library_inflight_covers.clear();
        self.image_engine.cache.clear_full_memory();
        self.gpu_manager.clear_document_textures();
        self.doc_dark_mode = false;
        self.library_root = None;
        self.library_items.clear();
        self.cached_filtered_library_indices.clear();
        self.last_scheduled_lib_range = None;
        self.current_library_index = None;
        self.last_reading_session = None;
        self.library_select_mode = false;
        self.library_selected.clear();
        self.library_selection_anchor = None;
        self.context_menu = None;
        self.content_type = ActiveContentType::None;
        self.mode = AppMode::ImageViewer;
        self.config.show_sidebar = false;
        self.config.show_info_panel = false;
        self.top_bar_target = 1.0;
        self.top_bar_anim = 1.0;
        self.page_jump_editing = false;
        self.reload_find_sync_and_catalog();
        self.schedule_home_tracked_covers()
    }

    /// Loads posters for every manga series in `home_catalog`, first-page covers for
    /// Pick Up / Next Up / Last 3 Finished chapters, and persistent JPEG thumbnails for History.
    pub fn schedule_home_tracked_covers(&mut self) -> Task<Message> {
        let mut tasks = Vec::new();
        let roots = self.active_section_roots();

        // 1. Series posters (custom poster -> local poster -> Chapter 1 page 1)
        for work in &self.home_catalog {
            let folder_key = work.folder_key.clone();
            if self.home_series_covers.contains_key(&folder_key)
                || !self.home_inflight_covers.insert(folder_key.clone())
            {
                continue;
            }
            let dir = work.folder_path.clone();
            let custom = work.custom_poster.clone();
            let cfg = self.config.clone();
            let trk = self.tracker.clone();
            let sem = self.library_cover_semaphore.clone();
            let img_eng = self.image_engine.clone();
            let mat = [
                (self.palette.bg_card.r * 255.0) as u8,
                (self.palette.bg_card.g * 255.0) as u8,
                (self.palette.bg_card.b * 255.0) as u8,
            ];

            tasks.push(Task::perform(
                async move {
                    let Ok(_permit) = sem.acquire_owned().await else {
                        return (folder_key, None);
                    };
                    let res = tokio::task::spawn_blocking(move || {
                        let entries = scan_library_entries(&dir, &cfg, &trk);
                        let (sw, sh, raw) = decode_manga_poster_cached(
                            &dir,
                            custom.as_deref(),
                            &entries,
                            &img_eng,
                        )?;
                        let prepared = aether_image::prepare_card_cover_rgba(
                            sw, sh, &raw, 384, 544, 22.0, false, mat,
                        );
                        Some(prepared)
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

        // 2. Chapter covers for Resume (Pick Up), Next Up, and Last 3 Finished
        let mut chapter_paths: Vec<PathBuf> = self
            .tracker
            .in_progress_resume_items_in_roots(&roots)
            .into_iter()
            .map(|r| r.chapter_path)
            .collect();
        for nu in &self.home_next_up {
            if !chapter_paths.contains(&nu.chapter_path) {
                chapter_paths.push(nu.chapter_path.clone());
            }
        }
        for nb in &self.home_new_chapters {
            if !chapter_paths.contains(&nb.latest_chapter_path) {
                chapter_paths.push(nb.latest_chapter_path.clone());
            }
        }
        for fav_str in &self.find_favorites {
            let fp = PathBuf::from(fav_str);
            if fp.is_file() && library_item_kind_for_path(&fp).is_some() && !chapter_paths.contains(&fp) {
                chapter_paths.push(fp);
            }
        }

        let mat = [
            (self.palette.bg_card.r * 255.0) as u8,
            (self.palette.bg_card.g * 255.0) as u8,
            (self.palette.bg_card.b * 255.0) as u8,
        ];

        for ch_path in chapter_paths {
            if self.home_chapter_covers.contains_key(&ch_path)
                || !self.home_inflight_chapter_covers.insert(ch_path.clone())
            {
                continue;
            }
            let Some(kind) = library_item_kind_for_path(&ch_path) else {
                self.home_inflight_chapter_covers.remove(&ch_path);
                continue;
            };
            let sem = self.library_cover_semaphore.clone();
            let img_eng = self.image_engine.clone();
            let p_clone = ch_path.clone();

            tasks.push(Task::perform(
                async move {
                    let Ok(_permit) = sem.acquire_owned().await else {
                        return (p_clone, None);
                    };
                    let p_inner = p_clone.clone();
                    let res = tokio::task::spawn_blocking(move || {
                        let (sw, sh, raw) = decode_library_cover_cached(&p_inner, kind, &img_eng)?;
                        let prepared = aether_image::prepare_card_cover_rgba(
                            sw, sh, &raw, 172, 248, 18.0, false, mat,
                        );
                        Some(prepared)
                    })
                    .await
                    .ok()
                    .flatten();
                    (p_clone, res)
                },
                |(path, opt)| match opt {
                    Some((width, height, rgba)) => Message::HomeChapterCoverReady {
                        path,
                        width,
                        height,
                        rgba,
                    },
                    None => Message::HomeChapterCoverFailed(path),
                },
            ));
        }

        // 3. Persistent History thumbnails (survive even after the original file is deleted!)
        let history_entries = self.tracker.history_sorted();
        for entry in history_entries.into_iter().take(60) {
            if let Some(tf) = entry.thumb_file.clone() {
                if self.history_covers.contains_key(&tf)
                    || !self.history_inflight_covers.insert(tf.clone())
                {
                    continue;
                }
                tasks.push(Task::perform(
                    async move {
                        let tf_inner = tf.clone();
                        let res = tokio::task::spawn_blocking(move || {
                            decode_history_thumb_file(&tf_inner)
                        })
                        .await
                        .ok()
                        .flatten();
                        (tf, res)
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
                ));
            } else {
                let p = PathBuf::from(&entry.chapter_path);
                if !p.exists() {
                    continue;
                }
                let Some(kind) = library_item_kind_for_path(&p) else {
                    continue;
                };
                let fk = entry.folder_key.clone();
                let ck = entry.chapter_key.clone();
                let img_eng = self.image_engine.clone();
                let sem = self.library_cover_semaphore.clone();
                tasks.push(Task::perform(
                    async move {
                        let Ok(_permit) = sem.acquire_owned().await else {
                            return None;
                        };
                        let saved = tokio::task::spawn_blocking(move || {
                            ensure_history_thumb_jpeg(&p, kind, &img_eng)
                        })
                        .await
                        .ok()
                        .flatten()?;
                        Some((fk, ck, saved))
                    },
                    |opt| match opt {
                        Some((folder_key, chapter_key, thumb_file)) => Message::HistoryThumbSaved {
                            folder_key,
                            chapter_key,
                            thumb_file,
                        },
                        None => Message::HistoryCoverFailed(String::new()),
                    },
                ));
            }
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
        if !self.anonymous_mode && self.is_path_under_manga_roots(parent) {
            self.tracker.ensure_tracked_folder(parent);
        }
        let entries = scan_library_entries(parent, &self.config, &self.tracker);
        if entries.is_empty() {
            self.library_root = None;
            self.library_items.clear();
            self.cached_filtered_library_indices.clear();
            self.current_library_index = None;
            return;
        }
        if self.tracker.is_folder_tracked(parent) {
            self.tracker.set_folder_total_chapters(parent, entries.len());
        }
        self.current_library_index = entries.iter().position(|e| e.path == active_path);
        self.library_root = Some(parent.to_path_buf());
        self.library_items = entries;
        self.recompute_filtered_library_indices();
    }

    pub fn open_library_folder(&mut self, dir: &Path) -> Task<Message> {
        let find_cfg = load_find_manga_config();
        self.find_manga_roots = find_cfg.manga_roots;
        self.find_custom_posters = find_cfg.custom_posters;
        let roots = self.all_tracked_roots();
        if merge_find_progress_into_tracker(&mut self.tracker, &roots) {
            let _ = self.tracker.save();
        }
        if !self.anonymous_mode && is_under_manga_root(dir, &roots) {
            self.tracker.ensure_tracked_folder(dir);
        }

        let items = scan_library_entries(dir, &self.config, &self.tracker);
        if items.is_empty() {
            return Task::none();
        }
        let switching_folder = self.library_root.as_deref() != Some(dir);
        self.reset_document_view_state();
        self.pdf_doc = None;
        self.cbz_doc = None;
        self.ocr_result = None;
        self.selected_ocr_words.clear();
        self.directory_files.clear();
        self.active_frame = None;
        self.base_frame = None;
        self.active_surface = None;
        self.base_surface = None;
        if switching_folder {
            self.library_covers.clear();
            self.library_inflight_covers.clear();
            self.library_failed_covers.clear();
            self.library_select_mode = false;
            self.library_selected.clear();
            self.library_selection_anchor = None;
            self.context_menu = None;
        }
        self.library_root = Some(dir.to_path_buf());
        let mut items = items;
        for it in &mut items {
            let canon_e = fs::canonicalize(&it.path)
                .unwrap_or_else(|_| it.path.clone())
                .to_string_lossy()
                .to_string();
            it.is_favorite = self.find_favorites.contains(&canon_e);
        }
        if self.tracker.is_folder_tracked(dir) {
            self.tracker.set_folder_total_chapters(dir, items.len());
            if !self.anonymous_mode {
                let _ = self.tracker.save();
            }
        }
        self.library_items = items;
        self.current_library_index = None;
        self.last_reading_session = None;
        self.library_filter.clear();
        self.library_filter_mode = LibraryFilterMode::All;
        self.recompute_filtered_library_indices();
        self.library_wheel_target_y = None;
        self.content_type = ActiveContentType::Library;
        self.mode = AppMode::ImageViewer;
        self.config.show_sidebar = false;
        self.config.show_info_panel = false;
        self.top_bar_target = 1.0;
        self.top_bar_anim = 1.0;
        self.page_jump_editing = false;
        let sidebar_w = if self.home_sidebar_collapsed {
            0.0
        } else {
            256.0
        };
        self.library_vp_size = (
            (self.window_width - sidebar_w).max(320.0),
            (self.window_height - HEADER_HEIGHT - 96.0).max(200.0),
        );

        let autoscroll_idx = self.tracked_resume_entry_index();
        self.library_pending_autoscroll = autoscroll_idx;
        self.library_scroll_y = autoscroll_idx
            .map(|i| self.compute_library_autoscroll_y(i))
            .unwrap_or(0.0);

        self.schedule_library_covers_for_visible()
    }

    /// Schedules RAM/QOI disk-cached cover thumbnails for the currently visible grid window
    /// (+1 row buffer). Promotes every visible item first so LRU never evicts an on-screen cover
    /// (fixing scroll flicker!), and skips early-return if any visible item is missing.
    pub fn schedule_library_covers_for_visible(&mut self) -> Task<Message> {
        let filtered_len = self.cached_filtered_library_indices.len();
        if filtered_len == 0 {
            return Task::none();
        }
        let metrics = self.library_grid_metrics(filtered_len);
        let Some((start, end)) = metrics.visible_item_range(self.library_scroll_y) else {
            return Task::none();
        };

        // 1. Promote all visible covers so LRU cannot evict anything currently on screen.
        let mut has_missing = false;
        for pos in start..=end {
            let Some(&entry_idx) = self.cached_filtered_library_indices.get(pos) else {
                continue;
            };
            let Some(entry) = self.library_items.get(entry_idx) else {
                continue;
            };
            if self.library_covers.contains(&entry.path) {
                self.library_covers.promote(&entry.path);
            } else if !self.library_inflight_covers.contains(&entry.path)
                && !self.library_failed_covers.contains(&entry.path)
            {
                has_missing = true;
            }
        }

        if self.last_scheduled_lib_range == Some((start, end)) && !has_missing {
            return Task::none();
        }
        self.last_scheduled_lib_range = Some((start, end));

        let mat = [
            (self.palette.bg_card.r * 255.0) as u8,
            (self.palette.bg_card.g * 255.0) as u8,
            (self.palette.bg_card.b * 255.0) as u8,
        ];

        let mut tasks = Vec::new();
        for pos in start..=end {
            let Some(&entry_idx) = self.cached_filtered_library_indices.get(pos) else {
                continue;
            };
            let Some(entry) = self.library_items.get(entry_idx) else {
                continue;
            };
            if self.library_covers.contains(&entry.path)
                || self.library_failed_covers.contains(&entry.path)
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
                        let (sw, sh, raw) = decode_library_cover_cached(&p_clone, kind, &img_eng)?;
                        let prepared = aether_image::prepare_card_cover_rgba(
                            sw,
                            sh,
                            &raw,
                            300,
                            420,
                            17.0,
                            false,
                            mat,
                        );
                        Some(prepared)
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
        if self.library_covers.len() > 48 {
            self.library_covers.clear();
        }
        self.doc_dark_mode = self.config.novel_auto_dark_mode
            && self
                .library_root
                .as_deref()
                .map(|r| self.is_path_under_novel_roots(r))
                .unwrap_or(false);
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
            self.save_current_doc_zoom(true);
            self.record_current_reading_progress(false, true);
            self.last_reading_session = match self.content_type {
                ActiveContentType::Pdf => self.pdf_doc.as_ref().map(|pdf| LastReadingSession {
                    chapter_index: self.current_library_index,
                    path: pdf.path.clone(),
                    page_index: self.pdf_page_index,
                    total_pages: pdf.page_count(),
                }),
                ActiveContentType::Cbz => self.cbz_doc.as_ref().map(|cbz| LastReadingSession {
                    chapter_index: self.current_library_index,
                    path: cbz.archive_path.clone(),
                    page_index: self.cbz_page_index,
                    total_pages: cbz.page_count(),
                }),
                ActiveContentType::Image => self.current_chapter_entry().map(|e| LastReadingSession {
                    chapter_index: self.current_library_index,
                    path: e.path.clone(),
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
            self.active_frame = None;
            self.base_frame = None;
            self.active_surface = None;
            self.base_surface = None;
            self.ocr_result = None;
            self.selected_ocr_words.clear();
            self.image_thumbs.clear();
            self.image_thumbs.shrink_to_fit();
            self.inflight_image_thumbs.clear();
            self.image_engine.cache.clear_full_memory();
            self.gpu_manager.clear_document_textures();
            self.doc_dark_mode = false;
            self.library_wheel_target_y = None;
            self.page_jump_editing = false;
            self.content_type = ActiveContentType::Library;
            self.mode = AppMode::ImageViewer;
            self.config.show_sidebar = false;
            self.config.show_info_panel = false;
            self.top_bar_target = 1.0;
            self.top_bar_anim = 1.0;
            let sidebar_w = if self.home_sidebar_collapsed {
                0.0
            } else {
                252.0
            };
            self.library_vp_size = (
                (self.window_width - sidebar_w).max(320.0),
                (self.window_height - HEADER_HEIGHT - 96.0).max(200.0),
            );
            self.library_pending_autoscroll = focus_idx;
            if let Some(idx) = focus_idx {
                self.library_scroll_y = self.compute_library_autoscroll_y(idx);
            }
            self.last_scheduled_lib_range = None;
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
