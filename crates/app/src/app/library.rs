use super::messages::{
    ActiveContentType, LastReadingSession, LibraryEntry, LibraryFilterMode, LibraryItemKind,
    LibrarySection, MangaWorkSummary, Message, NewChapterBatch, NextUpItem,
};
use super::AetherApp;
use crate::theme::HEADER_HEIGHT;
use crate::widgets::library_grid::LibraryGridMetrics;
use aether_archive::CbzDocument;
use aether_core::{
    extract_chapter_badge, is_under_root_or_work, load_find_manga_config,
    merge_find_progress_into_tracker_with_works, natural_cmp, smart_chapter_cmp,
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

        let (kind, title, sub_completed, sub_total, folder_img_count, folder_img_bytes) = if path.is_dir() {
            let has_direct_imgs = folder_contains_supported_image(&path);
            let has_direct_docs = folder_contains_manga_entries(&path);
            let has_nested_dirs = folder_has_readable_subdirs(&path, 3);
            if has_direct_imgs && !has_direct_docs && !has_nested_dirs {
                let (cnt, bytes) = count_folder_images_and_bytes(&path);
                (LibraryItemKind::ImageFolder, file_name, 0, 0, cnt, bytes)
            } else if has_direct_docs || has_nested_dirs || has_direct_imgs {
                let (sc, st, _, _) = recursive_folder_stats(&path, tracker, 4);
                (LibraryItemKind::SubFolder, file_name, sc, st, 0, 0)
            } else {
                continue;
            }
        } else if path.is_file() {
            let Some(doc_kind) = detect_doc_kind_for_file(&path) else {
                continue;
            };
            let ext_lc = path
                .extension()
                .and_then(|e| e.to_str())
                .map(|s| s.to_ascii_lowercase())
                .unwrap_or_default();
            // Keep full filename when extension is missing or numeric (e.g. `فصل النخبة--- المجلد 4.5` PDF!)
            let display_title = if (doc_kind == LibraryItemKind::Pdf && ext_lc == "pdf")
                || (doc_kind == LibraryItemKind::Epub && ext_lc == "epub")
                || (doc_kind == LibraryItemKind::Cbz && ext_lc == "cbz")
            {
                path.file_stem()
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or(file_name)
            } else {
                file_name
            };
            (doc_kind, display_title, 0, 0, 0, 0)
        } else {
            continue;
        };

        let file_meta = item.metadata().ok();
        let file_size_bytes = if kind == LibraryItemKind::ImageFolder && folder_img_bytes > 0 {
            folder_img_bytes
        } else {
            file_meta.as_ref().map(|m| m.len()).unwrap_or(0)
        };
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
        let (saved_page, total_pages, completed, is_new) = if kind == LibraryItemKind::SubFolder {
            let done = sub_total > 0 && sub_completed >= sub_total;
            (None, None, done, false)
        } else {
            let ch_prog = tracked_folder.and_then(|f| f.chapters.get(&ch_key));
            let sp = ch_prog
                .map(|c| c.page)
                .or_else(|| config.get_bookmark(&path));
            let tp = ch_prog
                .and_then(|c| (c.total_pages > 0).then_some(c.total_pages))
                .or_else(|| (kind == LibraryItemKind::ImageFolder && folder_img_count > 0).then_some(folder_img_count));
            let done = ch_prog.map(|c| c.completed).unwrap_or(false);
            let fresh = !done && newest_ts > 0 && now_secs.saturating_sub(newest_ts) <= 7 * 86_400;
            (sp, tp, done, fresh)
        };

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
            sub_completed,
            sub_total,
        });
    }

    entries.sort_by(|a, b| smart_chapter_cmp(&a.title, &b.title));
    for (idx, entry) in entries.iter_mut().enumerate() {
        entry.chapter_badge = extract_chapter_badge(&entry.title, idx + 1);
    }
    entries
}

fn is_standalone_poster_name(name: &str) -> bool {
    matches!(
        name.to_ascii_lowercase().as_str(),
        "poster.jpg"
            | "poster.jpeg"
            | "poster.png"
            | "poster.webp"
            | "folder.jpg"
            | "folder.jpeg"
            | "folder.png"
            | "folder.webp"
    )
}

/// Returns `true` when `dir` directly contains at least one non-poster supported image file.
pub fn folder_contains_supported_image(dir: &Path) -> bool {
    let Ok(rd) = fs::read_dir(dir) else {
        return false;
    };
    rd.filter_map(Result::ok).any(|e| {
        let p = e.path();
        if !p.is_file() || !FormatRegistry::is_supported_image_extension(&p) {
            return false;
        }
        let name = e.file_name().to_string_lossy().to_string();
        if name.starts_with('.') || is_standalone_poster_name(&name) {
            return false;
        }
        true
    })
}

fn count_folder_images_and_bytes(dir: &Path) -> (usize, u64) {
    let Ok(rd) = fs::read_dir(dir) else {
        return (0, 0);
    };
    let mut count = 0usize;
    let mut bytes = 0u64;
    for e in rd.filter_map(Result::ok) {
        let p = e.path();
        if !p.is_file() || !FormatRegistry::is_supported_image_extension(&p) {
            continue;
        }
        let name = e.file_name().to_string_lossy().to_string();
        if name.starts_with('.') {
            continue;
        }
        count += 1;
        bytes = bytes.saturating_add(e.metadata().map(|m| m.len()).unwrap_or(0));
    }
    (count, bytes)
}

/// Detects PDF/CBZ documents by extension first, and falls back to 5-byte magic sniffing ONLY
/// for extensionless or numeric-extension files (e.g. `فصل النخبة--- المجلد 4.5` which is a PDF!).
pub fn detect_doc_kind_for_file(path: &Path) -> Option<LibraryItemKind> {
    let ext = path
        .extension()
        .and_then(|x| x.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    if ext == "cbz" {
        return Some(LibraryItemKind::Cbz);
    }
    if ext == "pdf" {
        return Some(LibraryItemKind::Pdf);
    }
    if ext == "epub" {
        return Some(LibraryItemKind::Epub);
    }
    // Only sniff magic bytes when extension is empty or purely numeric (never touch .jpg/.mkv/.txt/etc.)
    if !ext.is_empty() && !ext.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    use std::io::Read;
    let mut f = fs::File::open(path).ok()?;
    let mut magic = [0u8; 5];
    let n = f.read(&mut magic).ok()?;
    if n >= 5 && &magic[..5] == b"%PDF-" {
        return Some(LibraryItemKind::Pdf);
    }
    if n >= 4 && ext.is_empty() && &magic[..4] == b"PK\x03\x04" {
        return Some(LibraryItemKind::Cbz);
    }
    None
}

fn folder_contains_manga_entries(dir: &Path) -> bool {
    let Ok(rd) = fs::read_dir(dir) else {
        return false;
    };
    rd.filter_map(Result::ok)
        .any(|e| {
            let p = e.path();
            p.is_file() && detect_doc_kind_for_file(&p).is_some()
        })
}

fn folder_has_readable_subdirs(dir: &Path, max_depth: usize) -> bool {
    if max_depth == 0 {
        return false;
    }
    let Ok(rd) = fs::read_dir(dir) else {
        return false;
    };
    rd.filter_map(Result::ok).any(|e| {
        let p = e.path();
        if !p.is_dir() {
            return false;
        }
        if e.file_name().to_string_lossy().starts_with('.') {
            return false;
        }
        folder_has_readable_content(&p, max_depth - 1)
    })
}

/// Returns true if `dir` directly or recursively (within `max_depth`) contains PDF/CBZ files
/// or supported image folders.
pub fn folder_has_readable_content(dir: &Path, max_depth: usize) -> bool {
    if folder_contains_manga_entries(dir) || folder_contains_supported_image(dir) {
        return true;
    }
    if max_depth == 0 {
        return false;
    }
    let Ok(rd) = fs::read_dir(dir) else {
        return false;
    };
    rd.filter_map(Result::ok).any(|e| {
        let p = e.path();
        if !p.is_dir() {
            return false;
        }
        if e.file_name().to_string_lossy().starts_with('.') {
            return false;
        }
        folder_has_readable_content(&p, max_depth - 1)
    })
}

/// Recursively collects `(completed_count, total_count, max_updated_at, has_in_progress)`
/// across nested folders (e.g., `Classroom of the Elite/السنة 1/...`).
pub fn recursive_folder_stats(
    dir: &Path,
    tracker: &LibraryTracker,
    max_depth: usize,
) -> (usize, usize, u64, bool) {
    let Ok(rd) = fs::read_dir(dir) else {
        return (0, 0, 0, false);
    };
    let tf = tracker.get_folder(dir);
    let mut completed = 0usize;
    let mut total = 0usize;
    let mut updated_at = tf.map(|f| f.updated_at).unwrap_or(0);
    let mut in_progress = false;

    for e in rd.filter_map(Result::ok) {
        let p = e.path();
        let name = e.file_name().to_string_lossy().to_string();
        if name.starts_with('.') {
            continue;
        }
        if p.is_file() {
            if detect_doc_kind_for_file(&p).is_none() {
                continue;
            }
            total += 1;
            let ch_key = LibraryTracker::chapter_key(&p);
            if let Some(ch) = tf.and_then(|f| f.chapters.get(&ch_key)) {
                if ch.completed {
                    completed += 1;
                } else if ch.page > 0 || ch.total_pages > 0 {
                    in_progress = true;
                }
                if ch.updated_at > updated_at {
                    updated_at = ch.updated_at;
                }
            }
        } else if p.is_dir() && max_depth > 0 {
            let has_imgs = folder_contains_supported_image(&p);
            let has_docs = folder_contains_manga_entries(&p);
            let has_sub = folder_has_readable_subdirs(&p, max_depth.saturating_sub(1));
            if has_imgs && !has_docs && !has_sub {
                total += 1;
                let ch_key = LibraryTracker::chapter_key(&p);
                if let Some(ch) = tf.and_then(|f| f.chapters.get(&ch_key)) {
                    if ch.completed {
                        completed += 1;
                    } else if ch.page > 0 || ch.total_pages > 0 {
                        in_progress = true;
                    }
                    if ch.updated_at > updated_at {
                        updated_at = ch.updated_at;
                    }
                }
            } else {
                let (sc, st, su, sip) = recursive_folder_stats(&p, tracker, max_depth - 1);
                completed += sc;
                total += st;
                if su > updated_at {
                    updated_at = su;
                }
                if sip {
                    in_progress = true;
                }
            }
        }
    }
    (completed, total, updated_at, in_progress)
}

/// Naturally walks nested folders to find the very first readable PDF/CBZ/ImageFolder for covers.
pub fn find_first_readable_entry_recursive(
    dir: &Path,
    max_depth: usize,
) -> Option<(PathBuf, LibraryItemKind)> {
    let rd = fs::read_dir(dir).ok()?;
    let mut children: Vec<(String, PathBuf)> = rd
        .filter_map(Result::ok)
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().to_string();
            if name.starts_with('.') {
                return None;
            }
            Some((name, e.path()))
        })
        .collect();
    children.sort_by(|a, b| smart_chapter_cmp(&a.0, &b.0));

    for (_, p) in &children {
        if p.is_file() {
            if let Some(kind) = library_item_kind_for_path(p) {
                return Some((p.clone(), kind));
            }
        }
    }
    if max_depth == 0 {
        return None;
    }
    for (_, p) in &children {
        if p.is_dir() {
            let has_imgs = folder_contains_supported_image(p);
            let has_docs = folder_contains_manga_entries(p);
            let has_sub = folder_has_readable_subdirs(p, max_depth - 1);
            if has_imgs && !has_docs && !has_sub {
                return Some((p.clone(), LibraryItemKind::ImageFolder));
            }
            if let Some(found) = find_first_readable_entry_recursive(p, max_depth - 1) {
                return Some(found);
            }
        }
    }
    None
}

/// Recursively collects readable files inside `dir` in smart natural order.
pub fn collect_recursive_readable_files(dir: &Path, max_depth: usize, out: &mut Vec<PathBuf>) {
    let Ok(rd) = fs::read_dir(dir) else {
        return;
    };
    let mut children: Vec<(String, PathBuf)> = rd
        .filter_map(Result::ok)
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().to_string();
            if name.starts_with('.') {
                return None;
            }
            Some((name, e.path()))
        })
        .collect();
    children.sort_by(|a, b| smart_chapter_cmp(&a.0, &b.0));

    for (_, p) in children {
        if p.is_file() {
            if detect_doc_kind_for_file(&p).is_some() {
                out.push(p);
            }
        } else if p.is_dir() && max_depth > 0 {
            let has_imgs = folder_contains_supported_image(&p);
            let has_docs = folder_contains_manga_entries(&p);
            let has_sub = folder_has_readable_subdirs(&p, max_depth - 1);
            if has_imgs && !has_docs && !has_sub {
                out.push(p);
            } else {
                collect_recursive_readable_files(&p, max_depth - 1, out);
            }
        }
    }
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
        detect_doc_kind_for_file(path)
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
        LibraryItemKind::Pdf | LibraryItemKind::Epub => {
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
        LibraryItemKind::SubFolder => {
            if let Some(poster) = local_poster_image_in_folder(path) {
                let key = ImageCacheSystem::compute_file_key(&poster);
                if let Some(hit) = engine.cache.get_or_load_disk_thumbnail(&key, COVER_THUMB_W) {
                    return Some(hit);
                }
                if let Ok(dyn_img) = image::open(&poster) {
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
            let (first_path, first_kind) = find_first_readable_entry_recursive(path, 4)?;
            decode_library_cover_cached(&first_path, first_kind, engine)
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

    if let Some(first_chapter) = entries.first() {
        if let Some(res) =
            decode_library_cover_cached(&first_chapter.path, first_chapter.kind, engine)
        {
            return Some(res);
        }
    }
    let (first_path, first_kind) = find_first_readable_entry_recursive(work_dir, 4)?;
    decode_library_cover_cached(&first_path, first_kind, engine)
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
        for r in self
            .find_novel_roots
            .iter()
            .chain(self.config.novel_root_folders.iter())
        {
            let canon = fs::canonicalize(r).unwrap_or_else(|_| r.clone());
            if canon.is_dir() && !out.contains(&canon) {
                out.push(canon);
            }
        }
        out
    }

    pub fn all_manga_works(&self) -> Vec<PathBuf> {
        let mut out = Vec::new();
        for w in &self.config.manga_work_folders {
            let canon = fs::canonicalize(w).unwrap_or_else(|_| w.clone());
            if canon.is_dir() && !out.contains(&canon) {
                out.push(canon);
            }
        }
        out
    }

    pub fn all_novel_works(&self) -> Vec<PathBuf> {
        let mut out = Vec::new();
        for w in &self.config.novel_work_folders {
            let canon = fs::canonicalize(w).unwrap_or_else(|_| w.clone());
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

    pub fn active_section_works(&self) -> Vec<PathBuf> {
        match self.library_section {
            LibrarySection::Manga => self.all_manga_works(),
            LibrarySection::Novels => self.all_novel_works(),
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

    pub fn all_tracked_works(&self) -> Vec<PathBuf> {
        let mut out = self.all_manga_works();
        for w in self.all_novel_works() {
            if !out.contains(&w) {
                out.push(w);
            }
        }
        out
    }

    pub fn is_path_under_novel_roots(&self, dir: &Path) -> bool {
        let check = if dir.is_file() {
            dir.parent().unwrap_or(dir)
        } else {
            dir
        };
        let roots = self.all_novel_roots();
        let works = self.all_novel_works();
        is_under_root_or_work(check, &roots, &works)
    }

    pub fn is_path_under_manga_roots(&self, dir: &Path) -> bool {
        let check = if dir.is_file() {
            dir.parent().unwrap_or(dir)
        } else {
            dir
        };
        let roots = self.all_tracked_roots();
        let works = self.all_tracked_works();
        is_under_root_or_work(check, &roots, &works)
    }

    pub fn is_active_file_in_tracked_library(&self) -> bool {
        let Some(root) = self.library_root.as_deref() else {
            return false;
        };
        self.is_path_under_manga_roots(root) && self.tracker.is_folder_tracked(root)
    }

    pub fn reload_find_sync_and_catalog(&mut self) {
        let find_cfg = load_find_manga_config();
        self.find_manga_roots = find_cfg.manga_roots;
        self.find_novel_roots = find_cfg.novel_roots;
        self.find_custom_posters = find_cfg.custom_posters;
        let (favs, hid) = aether_core::load_find_favorites_and_hidden();
        self.find_favorites = favs;
        self.find_hidden = hid;
        let roots = self.all_tracked_roots();
        let works = self.all_tracked_works();
        if merge_find_progress_into_tracker_with_works(&mut self.tracker, &roots, &works) {
            let _ = self.tracker.save();
        }
        self.refresh_home_catalog();
    }

    pub fn is_folder_archived(&self, dir: &Path) -> bool {
        let canon = fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf());
        self.config.archived_folders.iter().any(|p| {
            fs::canonicalize(p).unwrap_or_else(|_| p.clone()) == canon
        })
    }

    pub fn refresh_home_catalog(&mut self) {
        let mut seen = HashSet::new();
        let mut catalog = Vec::new();
        let mut archived = Vec::new();
        let roots = self.active_section_roots();
        let works = self.active_section_works();

        // 1. Discover all series folders under Find + AetherView parent roots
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
                if !folder_has_readable_content(&p, 5) {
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
                let (completed_count, total_chapters, updated_at, has_in_progress) =
                    recursive_folder_stats(&p, &self.tracker, 5);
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
                    updated_at,
                    has_in_progress,
                    is_favorite,
                    custom_poster,
                });
            }
        }

        // 2. Add standalone single works registered via "Add Manga" / "Add Novel" directly
        //    (e.g., `Classroom of the Elite` stays one work rather than splitting into children).
        for work_dir in &works {
            if !work_dir.is_dir() {
                continue;
            }
            let key = LibraryTracker::canonical_folder_key(work_dir);
            if self.find_hidden.contains(&key) || !seen.insert(key.clone()) {
                continue;
            }
            let name = work_dir
                .file_name()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_else(|| work_dir.to_string_lossy().to_string());
            let tf = self.tracker.folders.get(&key);
            let (completed_count, total_chapters, updated_at, has_in_progress) =
                recursive_folder_stats(work_dir, &self.tracker, 5);
            let is_favorite = self.find_favorites.contains(&key);
            let custom_poster = self.find_custom_posters.get(&key).cloned();

            catalog.push(MangaWorkSummary {
                folder_path: work_dir.clone(),
                folder_key: key,
                display_name: tf
                    .map(|f| f.display_name.clone())
                    .filter(|s| !s.is_empty())
                    .unwrap_or(name),
                root_label: "Added".into(),
                pinned: tf.map(|f| f.pinned).unwrap_or(false),
                completed_count,
                total_chapters,
                updated_at,
                has_in_progress,
                is_favorite,
                custom_poster,
            });
        }

        catalog.sort_by(|a, b| {
            b.pinned
                .cmp(&a.pinned)
                .then_with(|| b.updated_at.cmp(&a.updated_at))
                .then_with(|| natural_cmp(&a.display_name, &b.display_name))
        });

        let mut active_catalog = Vec::with_capacity(catalog.len());
        for w in catalog {
            if self.is_folder_archived(&w.folder_path) {
                archived.push(w);
            } else {
                active_catalog.push(w);
            }
        }
        let catalog = active_catalog;

        // Compute dynamic Next Up items ONLY for works that have >=1 finished chapter
        // and no currently in-progress chapter.
        let in_progress_keys: HashSet<String> = self
            .tracker
            .in_progress_resume_items_in_scope(&roots, &works)
            .into_iter()
            .map(|r| LibraryTracker::canonical_folder_key(Path::new(&r.folder_path)))
            .collect();

        let mut next_up = Vec::new();
        for work in &catalog {
            if in_progress_keys.contains(&work.folder_key) || work.completed_count == 0 {
                continue;
            }
            let work_updated_at = self
                .tracker
                .folders
                .get(&work.folder_key)
                .map(|tf| {
                    tf.chapters
                        .values()
                        .filter(|c| c.completed)
                        .map(|c| c.updated_at)
                        .max()
                        .unwrap_or(tf.updated_at)
                })
                .unwrap_or(work.updated_at);
            let mut all_paths = Vec::new();
            collect_recursive_readable_files(&work.folder_path, 4, &mut all_paths);
            if all_paths.is_empty() {
                continue;
            }
            let mut last_done_ts = work_updated_at;
            let items: Vec<(PathBuf, String, bool)> = all_paths
                .into_iter()
                .map(|p| {
                    let parent = p.parent().unwrap_or(&work.folder_path);
                    let ch = self.tracker.chapter_progress(parent, &p);
                    let completed = ch.map(|c| c.completed).unwrap_or(false);
                    if completed {
                        if let Some(c) = ch {
                            if c.updated_at > last_done_ts {
                                last_done_ts = c.updated_at;
                            }
                        }
                    }
                    let title = p
                        .file_stem()
                        .or_else(|| p.file_name())
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or_default();
                    (p, title, completed)
                })
                .collect();
            let last_done_idx = items.iter().rposition(|(_, _, done)| *done);
            let last_done_title = last_done_idx
                .and_then(|i| items.get(i))
                .map(|(_, title, _)| title.clone())
                .unwrap_or_default();

            let next_entry = last_done_idx
                .and_then(|i| items.iter().skip(i + 1).find(|(_, _, done)| !*done))
                .or_else(|| items.iter().find(|(_, _, done)| !*done));

            if let Some((path, chapter_title, _)) = next_entry {
                next_up.push(NextUpItem {
                    folder_path: work.folder_path.clone(),
                    folder_name: work.display_name.clone(),
                    chapter_path: path.clone(),
                    chapter_title: chapter_title.clone(),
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
            let mut all_paths = Vec::new();
            collect_recursive_readable_files(&work.folder_path, 4, &mut all_paths);
            let mut fresh: Vec<(u64, PathBuf, String, String, bool)> = Vec::new();
            for (idx, p) in all_paths.into_iter().enumerate() {
                let canon_e = fs::canonicalize(&p)
                    .unwrap_or_else(|_| p.clone())
                    .to_string_lossy()
                    .to_string();
                if self.find_hidden.contains(&canon_e) {
                    continue;
                }
                let ts = fs::metadata(&p)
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
                    let parent = p.parent().unwrap_or(&work.folder_path);
                    let completed = self
                        .tracker
                        .chapter_progress(parent, &p)
                        .map(|c| c.completed)
                        .unwrap_or(false);
                    let title = p
                        .file_stem()
                        .or_else(|| p.file_name())
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or_default();
                    let badge = aether_core::natural_sort::extract_chapter_badge(&title, idx + 1);
                    fresh.push((ts, p, badge, title, completed));
                }
            }
            if fresh.is_empty() {
                continue;
            }
            fresh.sort_by(|a, b| b.0.cmp(&a.0));
            let newest_ts = fresh[0].0;
            let all_read = fresh.iter().all(|(_, _, _, _, done)| *done);
            if all_read {
                continue;
            }
            let badge = if fresh.len() == 1 {
                format!("{} Added", fresh[0].2)
            } else {
                format!("{} New", fresh.len())
            };
            let headline = if fresh.len() == 1 {
                fresh[0].3.clone()
            } else {
                format!("{} New Chapters", fresh.len())
            };
            new_batches.push(NewChapterBatch {
                folder_path: work.folder_path.clone(),
                folder_name: work.display_name.clone(),
                latest_chapter_path: fresh[0].1.clone(),
                badge,
                headline,
                newest_ts,
            });
        }
        new_batches.sort_by(|a, b| b.newest_ts.cmp(&a.newest_ts));

        self.home_catalog = catalog;
        self.home_archived_catalog = archived;
        self.home_next_up = next_up;
        self.home_new_chapters = new_batches;

        // Prune stale series covers so switching sections / hiding series frees RAM immediately.
        let valid_keys: HashSet<&str> = self
            .home_catalog
            .iter()
            .chain(self.home_archived_catalog.iter())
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

        let ordered_keys: Vec<String> = self
            .library_items
            .iter()
            .filter(|e| e.kind != LibraryItemKind::SubFolder)
            .map(|e| e.chapter_key.clone())
            .collect();
        let newly_completed = self
            .tracker
            .record_progress_smart(
                &root,
                &entry_path,
                page,
                total_pages,
                force_completed,
                Some("PC"),
                &ordered_keys,
                None,
                None,
                false,
            )
            .newly_completed;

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

        // 1. Series posters (custom poster -> local poster -> Chapter 1 page 1) for active & archived
        for work in self.home_catalog.iter().chain(self.home_archived_catalog.iter()) {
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
        let works = self.active_section_works();
        let mut chapter_paths: Vec<PathBuf> = self
            .tracker
            .in_progress_resume_items_in_scope(&roots, &works)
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

        // 3. Persistent History thumbnails ONLY for the current 50-item page (keeps RAM lean!)
        let history_entries = self.filtered_history_entries();
        let start = self.history_page.saturating_mul(50).min(history_entries.len());
        let end = (start + 50).min(history_entries.len());
        if self.history_covers.len() > 140 {
            self.history_covers.clear();
        }
        for entry in history_entries[start..end].iter() {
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
            self.library_root = None;
            self.library_items.clear();
            self.cached_filtered_library_indices.clear();
            self.current_library_index = None;
            return;
        };
        // Standalone PDFs/Images outside tracked Manga or Novels stay 100% pure viewers!
        if !self.is_path_under_manga_roots(parent) {
            self.library_root = None;
            self.library_items.clear();
            self.cached_filtered_library_indices.clear();
            self.current_library_index = None;
            return;
        }
        if !self.anonymous_mode {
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
        self.find_novel_roots = find_cfg.novel_roots;
        self.find_custom_posters = find_cfg.custom_posters;
        let roots = self.all_tracked_roots();
        let works = self.all_tracked_works();
        if merge_find_progress_into_tracker_with_works(&mut self.tracker, &roots, &works) {
            let _ = self.tracker.save();
        }
        if !self.anonymous_mode && is_under_root_or_work(dir, &roots, &works) {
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
        self.library_filter_mode = self.default_library_filter_mode();
        self.library_inflight_blurred.clear();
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

    pub fn default_library_filter_mode(&self) -> LibraryFilterMode {
        match self.config.default_grid_filter {
            aether_core::DefaultGridFilter::All => LibraryFilterMode::All,
            aether_core::DefaultGridFilter::Unread => LibraryFilterMode::Unread,
        }
    }

    pub fn is_current_folder_blur_unread(&self) -> bool {
        self.library_root
            .as_deref()
            .map(|d| self.config.is_folder_blur_unread(d))
            .unwrap_or(false)
    }

    pub fn blur_toggle_target_dir(&self) -> Option<PathBuf> {
        self.library_breadcrumbs()
            .first()
            .map(|(_, p)| p.clone())
            .or_else(|| self.library_root.clone())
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
        let blur_unread = self.is_current_folder_blur_unread();

        // 1. Promote all visible covers so LRU cannot evict anything currently on screen.
        let mut has_missing = false;
        for pos in start..=end {
            let Some(&entry_idx) = self.cached_filtered_library_indices.get(pos) else {
                continue;
            };
            let Some(entry) = self.library_items.get(entry_idx) else {
                continue;
            };
            let use_blur = blur_unread && !entry.completed;
            if use_blur {
                if self.library_blurred_covers.contains(&entry.path) {
                    self.library_blurred_covers.promote(&entry.path);
                } else if !self.library_inflight_blurred.contains(&entry.path)
                    && !self.library_failed_covers.contains(&entry.path)
                {
                    has_missing = true;
                }
            } else if self.library_covers.contains(&entry.path) {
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
            let use_blur = blur_unread && !entry.completed;
            if self.library_failed_covers.contains(&entry.path) {
                continue;
            }
            if use_blur {
                if self.library_blurred_covers.contains(&entry.path)
                    || !self.library_inflight_blurred.insert(entry.path.clone())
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
                            let (sw, sh, raw) =
                                decode_library_cover_cached(&p_clone, kind, &img_eng)?;
                            let prepared = aether_image::prepare_blurred_card_cover_rgba(
                                sw, sh, &raw, 150, 210, 8.5, mat,
                            );
                            Some(prepared)
                        })
                        .await
                        .ok()
                        .flatten();
                        (path, res)
                    },
                    |(path, opt)| match opt {
                        Some((width, height, rgba)) => Message::LibraryBlurredCoverReady {
                            path,
                            width,
                            height,
                            rgba,
                        },
                        None => Message::LibraryCoverFailed(path),
                    },
                ));
            } else {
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
                            let (sw, sh, raw) =
                                decode_library_cover_cached(&p_clone, kind, &img_eng)?;
                            let prepared = aether_image::prepare_card_cover_rgba(
                                sw, sh, &raw, 300, 420, 17.0, false, mat,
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
        self.doc_dark_mode = false;
        self.current_library_index = Some(idx);
        self.top_bar_target = 0.0;
        self.top_bar_anim = 0.0;
        self.page_jump_editing = false;
        match entry.kind {
            LibraryItemKind::SubFolder => {
                self.push_nav_history();
                self.trigger_slide_transition(180.0, 0.0);
                self.open_library_folder(&entry.path)
            }
            LibraryItemKind::Cbz
            | LibraryItemKind::Pdf
            | LibraryItemKind::Epub
            | LibraryItemKind::ImageFolder => {
                self.load_path_command(entry.path)
            }
        }
    }

    /// Returns the parent folder when browsing inside a nested subfolder strictly below a
    /// registered manga/novel root or single work (e.g., `السنة 1` -> `Classroom of the Elite`).
    pub fn library_parent_inside_roots(&self) -> Option<PathBuf> {
        let cur = self.library_root.as_ref()?;
        let parent = cur.parent()?;
        let roots = self.all_tracked_roots();
        let works = self.all_tracked_works();
        if is_under_root_or_work(parent, &roots, &works) {
            Some(parent.to_path_buf())
        } else {
            None
        }
    }

    /// Breadcrumb trail from the Level-1 work folder down to `self.library_root`.
    pub fn library_breadcrumbs(&self) -> Vec<(String, PathBuf)> {
        let Some(cur) = self.library_root.as_ref() else {
            return Vec::new();
        };
        let roots = self.all_tracked_roots();
        let works = self.all_tracked_works();
        let mut chain = Vec::new();
        let mut cursor = cur.to_path_buf();
        loop {
            let name = cursor
                .file_name()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_else(|| cursor.to_string_lossy().to_string());
            chain.push((name, cursor.clone()));
            if !is_under_root_or_work(&cursor, &roots, &works) {
                break;
            }
            match cursor.parent() {
                Some(parent) if is_under_root_or_work(parent, &roots, &works) => {
                    cursor = parent.to_path_buf();
                }
                _ => break,
            }
        }
        chain.reverse();
        chain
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
                    return self.load_path_command(entry.path);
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
    pub fn filtered_history_entries(&self) -> Vec<aether_core::ReadingHistoryEntry> {
        let q = self.history_search_query.trim().to_lowercase();
        let work_filter = self.history_filter_work.as_deref();
        let vol_filter = self.history_filter_volume.as_deref();
        let num_filter = self.history_filter_number.trim().to_lowercase();

        self.tracker
            .history_sorted()
            .into_iter()
            .filter(|e| {
                if let Some(wf) = work_filter {
                    if !wf.is_empty() && e.folder_name != wf {
                        return false;
                    }
                }
                let (ext_vol, ext_ch) =
                    aether_core::extract_volume_and_chapter_numbers(&e.chapter_title);
                let vol_val = e.volume_number.as_deref().or(ext_vol.as_deref());
                let ch_val = e.chapter_number.as_deref().or(ext_ch.as_deref());

                if let Some(vf) = vol_filter {
                    if !vf.is_empty() && vol_val != Some(vf) {
                        return false;
                    }
                }
                if !num_filter.is_empty() {
                    let match_ch = ch_val
                        .map(|s| s.to_lowercase() == num_filter || s.to_lowercase().contains(&num_filter))
                        .unwrap_or(false);
                    let match_vol = vol_val
                        .map(|s| s.to_lowercase() == num_filter)
                        .unwrap_or(false);
                    let match_badge = e
                        .chapter_badge
                        .as_deref()
                        .map(|s| s.to_lowercase().contains(&num_filter))
                        .unwrap_or(false);
                    if !match_ch && !match_vol && !match_badge {
                        return false;
                    }
                }
                if !q.is_empty() {
                    let ok = e.chapter_title.to_lowercase().contains(&q)
                        || e.folder_name.to_lowercase().contains(&q)
                        || e.read_date
                            .as_deref()
                            .map(|d| d.to_lowercase().contains(&q))
                            .unwrap_or(false)
                        || e.chapter_badge
                            .as_deref()
                            .map(|b| b.to_lowercase().contains(&q))
                            .unwrap_or(false);
                    if !ok {
                        return false;
                    }
                }
                true
            })
            .collect()
    }

    pub fn history_filter_options(&self) -> (Vec<String>, Vec<String>) {
        let mut works_set = std::collections::BTreeSet::new();
        let mut vols_set = std::collections::BTreeSet::new();
        let wf = self.history_filter_work.as_deref();

        for e in &self.tracker.history {
            if !e.folder_name.is_empty() {
                works_set.insert(e.folder_name.clone());
            }
            if wf.map(|w| w.is_empty() || w == e.folder_name).unwrap_or(true) {
                let (ext_vol, _) =
                    aether_core::extract_volume_and_chapter_numbers(&e.chapter_title);
                if let Some(v) = e.volume_number.as_deref().or(ext_vol.as_deref()) {
                    vols_set.insert(v.to_string());
                }
            }
        }
        let mut works: Vec<String> = works_set.into_iter().collect();
        works.sort_by(|a, b| natural_cmp(a, b));
        let mut vols: Vec<String> = vols_set.into_iter().collect();
        vols.sort_by(|a, b| natural_cmp(a, b));
        (works, vols)
    }

    pub fn schedule_mummified_covers(&mut self) -> Task<Message> {
        let mut tasks = Vec::new();
        let thumbs_dir = aether_core::MummifiedStore::thumbs_dir();
        for ch in &self.mummified_store.chapters {
            if self.mummified_covers.contains_key(&ch.id)
                || !self.mummified_inflight_covers.insert(ch.id.clone())
            {
                continue;
            }
            let id = ch.id.clone();
            let thumb_path = ch.thumb_file.as_ref().map(|tf| thumbs_dir.join(tf));
            let stored_path = PathBuf::from(&ch.stored_path);
            let img_eng = self.image_engine.clone();
            let sem = self.library_cover_semaphore.clone();
            tasks.push(Task::perform(
                async move {
                    let Ok(_permit) = sem.acquire_owned().await else {
                        return (id, None);
                    };
                    let res = tokio::task::spawn_blocking(move || {
                        if let Some(tp) = thumb_path.filter(|p| p.is_file()) {
                            let img = image::open(tp).ok()?.to_rgba8();
                            let (w, h) = img.dimensions();
                            let (_, _, prepared) = aether_image::prepare_card_cover_rgba(
                                w,
                                h,
                                img.as_raw(),
                                172,
                                248,
                                16.0,
                                false,
                                [20, 20, 22],
                            );
                            return Some((172, 248, prepared));
                        }
                        let kind = library_item_kind_for_path(&stored_path)?;
                        let (sw, sh, raw) =
                            decode_library_cover_cached(&stored_path, kind, &img_eng)?;
                        let (_, _, prepared) = aether_image::prepare_card_cover_rgba(
                            sw,
                            sh,
                            &raw,
                            172,
                            248,
                            16.0,
                            false,
                            [20, 20, 22],
                        );
                        Some((172, 248, prepared))
                    })
                    .await
                    .ok()
                    .flatten();
                    (id, res)
                },
                |(id, opt)| match opt {
                    Some((width, height, rgba)) => Message::MummifiedCoverReady {
                        id,
                        width,
                        height,
                        rgba,
                    },
                    None => Message::MummifiedCoverFailed(id),
                },
            ));
        }
        if tasks.is_empty() {
            Task::none()
        } else {
            Task::batch(tasks)
        }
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
        fs::write(tmp.join("Chapter 11.epub"), b"").unwrap();

        let cfg = AppConfig::default();
        let tracker = LibraryTracker::default();
        let items = scan_library_entries(&tmp, &cfg, &tracker);
        let names: Vec<&str> = items.iter().map(|i| i.title.as_str()).collect();
        assert_eq!(names, vec!["Chapter 1", "Chapter 2", "Chapter 10", "Chapter 11"]);
        assert_eq!(items[0].kind, LibraryItemKind::Pdf);
        assert_eq!(items[1].kind, LibraryItemKind::Cbz);
        assert_eq!(items[2].kind, LibraryItemKind::ImageFolder);
        assert_eq!(items[3].kind, LibraryItemKind::Epub);

        let _ = fs::remove_dir_all(&tmp);
    }
}
