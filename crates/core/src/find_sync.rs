use crate::tracking::LibraryTracker;
use serde_json::{Map, Value};
use std::collections::{HashMap, HashSet};
use std::fs::{self, File, OpenOptions};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Default)]
pub struct FindMangaConfig {
    pub manga_roots: Vec<PathBuf>,
    pub novel_roots: Vec<PathBuf>,
    pub custom_posters: HashMap<String, PathBuf>,
}

pub fn find_config_dir() -> Option<PathBuf> {
    if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
        if !xdg.trim().is_empty() {
            return Some(PathBuf::from(xdg).join("find"));
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        if !home.trim().is_empty() {
            return Some(PathBuf::from(home).join(".config").join("find"));
        }
    }
    None
}

pub fn find_config_file() -> Option<PathBuf> {
    Some(find_config_dir()?.join("config.json"))
}

pub fn find_progress_file() -> Option<PathBuf> {
    Some(find_config_dir()?.join("media_progress.json"))
}

pub fn load_find_manga_config() -> FindMangaConfig {
    let Some(cfg_path) = find_config_file() else {
        return FindMangaConfig::default();
    };
    load_find_manga_config_from(&cfg_path)
}

pub fn load_find_manga_config_from(cfg_path: &Path) -> FindMangaConfig {
    let mut out = FindMangaConfig::default();
    let Ok(raw) = fs::read_to_string(cfg_path) else {
        return out;
    };
    let Ok(val) = serde_json::from_str::<Value>(&raw) else {
        return out;
    };

    if let Some(libs) = val.get("media_libraries").and_then(Value::as_array) {
        for item in libs {
            let Some(obj) = item.as_object() else {
                continue;
            };
            let mode = obj.get("mode").and_then(Value::as_str).unwrap_or("");
            if mode != "manga" && mode != "novels" {
                continue;
            }
            if let Some(p_str) = obj.get("path").and_then(Value::as_str) {
                let p = PathBuf::from(p_str);
                if p.is_dir() {
                    let canon = fs::canonicalize(&p).unwrap_or(p);
                    if mode == "manga" && !out.manga_roots.contains(&canon) {
                        out.manga_roots.push(canon);
                    } else if mode == "novels" && !out.novel_roots.contains(&canon) {
                        out.novel_roots.push(canon);
                    }
                }
            }
        }
    }

    if let Some(posters) = val.get("manga_custom_posters").and_then(Value::as_object) {
        for (k, v) in posters {
            if let Some(poster_str) = v.as_str() {
                let pp = PathBuf::from(poster_str);
                if pp.is_file() {
                    let folder_canon = fs::canonicalize(k)
                        .unwrap_or_else(|_| PathBuf::from(k))
                        .to_string_lossy()
                        .to_string();
                    out.custom_posters.insert(folder_canon, pp);
                }
            }
        }
    }

    out
}

pub fn is_under_manga_root(dir: &Path, roots: &[PathBuf]) -> bool {
    let canon = fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf());
    roots.iter().any(|root| {
        let r_canon = fs::canonicalize(root).unwrap_or_else(|_| root.clone());
        canon != r_canon && canon.starts_with(&r_canon)
    })
}

/// Returns `true` when `dir` is strictly inside a registered parent root OR equal to / inside
/// a standalone registered single work folder (such as `Classroom of the Elite`).
pub fn is_under_root_or_work(dir: &Path, roots: &[PathBuf], works: &[PathBuf]) -> bool {
    if is_under_manga_root(dir, roots) {
        return true;
    }
    let canon = fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf());
    works.iter().any(|work| {
        let w_canon = fs::canonicalize(work).unwrap_or_else(|_| work.clone());
        canon == w_canon || canon.starts_with(&w_canon)
    })
}

fn is_manga_chapter_ext(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|s| matches!(s.to_ascii_lowercase().as_str(), "cbz" | "pdf" | "epub"))
        .unwrap_or(false)
}

#[cfg(unix)]
struct FlockGuard {
    _file: File,
}

#[cfg(unix)]
impl FlockGuard {
    fn lock(lock_path: &Path) -> Option<Self> {
        use std::os::unix::io::AsRawFd;
        unsafe extern "C" {
            fn flock(fd: i32, operation: i32) -> i32;
        }
        const LOCK_EX: i32 = 2;
        let file = OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(lock_path)
            .ok()?;
        let rc = unsafe { flock(file.as_raw_fd(), LOCK_EX) };
        if rc == 0 {
            Some(Self { _file: file })
        } else {
            None
        }
    }
}

#[cfg(unix)]
impl Drop for FlockGuard {
    fn drop(&mut self) {
        use std::os::unix::io::AsRawFd;
        unsafe extern "C" {
            fn flock(fd: i32, operation: i32) -> i32;
        }
        const LOCK_UN: i32 = 8;
        unsafe {
            let _ = flock(self._file.as_raw_fd(), LOCK_UN);
        }
    }
}

fn build_find_progress_entry(
    page: usize,
    total_pages: usize,
    completed: bool,
    updated_at: u64,
) -> Value {
    let (position, duration, progress) = if completed {
        let dur = total_pages.max(1) as f64;
        (total_pages as f64, dur, 1.0_f64)
    } else if page > 0 && total_pages > 0 {
        let pos = (page + 1).min(total_pages) as f64;
        let dur = total_pages as f64;
        let prog = (pos / dur).min(0.99);
        (pos, dur, prog)
    } else {
        (0.0, total_pages as f64, 0.0)
    };

    let mut obj = Map::new();
    obj.insert("position".into(), Value::from((position * 100.0).round() / 100.0));
    obj.insert("duration".into(), Value::from((duration * 100.0).round() / 100.0));
    obj.insert(
        "progress".into(),
        Value::from((progress * 10000.0).round() / 10000.0),
    );
    obj.insert("watched".into(), Value::from(completed));
    obj.insert("ext_sub".into(), Value::from(""));
    obj.insert("auto_marked_on_next".into(), Value::from(false));
    obj.insert("media_type".into(), Value::from("manga"));
    obj.insert("page".into(), Value::from(page));
    obj.insert("total_pages".into(), Value::from(total_pages));
    obj.insert("updated_at".into(), Value::from(updated_at as f64));
    Value::Object(obj)
}

pub fn sync_chapter_progress_to_find(
    chapter_path: &Path,
    page: usize,
    total_pages: usize,
    completed: bool,
    updated_at: u64,
) {
    let Some(prog_path) = find_progress_file() else {
        return;
    };
    sync_chapter_progress_to_find_at(&prog_path, chapter_path, page, total_pages, completed, updated_at);
}

pub fn sync_chapter_progress_to_find_at(
    prog_path: &Path,
    chapter_path: &Path,
    page: usize,
    total_pages: usize,
    completed: bool,
    updated_at: u64,
) {
    let Some(parent) = prog_path.parent() else {
        return;
    };
    let _ = fs::create_dir_all(parent);
    let lock_path = prog_path.with_extension("json.lock");
    #[cfg(unix)]
    let _guard = FlockGuard::lock(&lock_path);

    let mut root: Map<String, Value> = fs::read_to_string(prog_path)
        .ok()
        .and_then(|s| serde_json::from_str::<Value>(&s).ok())
        .and_then(|v| v.as_object().cloned())
        .unwrap_or_default();

    let key = fs::canonicalize(chapter_path)
        .unwrap_or_else(|_| chapter_path.to_path_buf())
        .to_string_lossy()
        .to_string();

    root.insert(
        key,
        build_find_progress_entry(page, total_pages, completed, updated_at),
    );

    if let Ok(json) = serde_json::to_string_pretty(&Value::Object(root)) {
        let tmp = prog_path.with_extension(format!("json.tmp.{}", std::process::id()));
        if fs::write(&tmp, json).is_ok() {
            let _ = fs::rename(&tmp, prog_path);
        }
    }
}

pub fn sync_folder_chapters_to_find(folder: &crate::tracking::TrackedFolder) {
    let Some(prog_path) = find_progress_file() else {
        return;
    };
    sync_folder_chapters_to_find_at(&prog_path, folder);
}

pub fn sync_folder_chapters_to_find_at(
    prog_path: &Path,
    folder: &crate::tracking::TrackedFolder,
) {
    if folder.chapters.is_empty() {
        return;
    }
    let Some(parent) = prog_path.parent() else {
        return;
    };
    let _ = fs::create_dir_all(parent);
    let lock_path = prog_path.with_extension("json.lock");
    #[cfg(unix)]
    let _guard = FlockGuard::lock(&lock_path);

    let mut root: Map<String, Value> = fs::read_to_string(prog_path)
        .ok()
        .and_then(|s| serde_json::from_str::<Value>(&s).ok())
        .and_then(|v| v.as_object().cloned())
        .unwrap_or_default();

    let dir = Path::new(&folder.folder_path);
    for (ch_key, ch) in &folder.chapters {
        let ch_path = dir.join(ch_key);
        let key = fs::canonicalize(&ch_path)
            .unwrap_or(ch_path)
            .to_string_lossy()
            .to_string();
        root.insert(
            key,
            build_find_progress_entry(ch.page, ch.total_pages, ch.completed, ch.updated_at),
        );
    }

    if let Ok(json) = serde_json::to_string_pretty(&Value::Object(root)) {
        let tmp = prog_path.with_extension(format!("json.tmp.{}", std::process::id()));
        if fs::write(&tmp, json).is_ok() {
            let _ = fs::rename(&tmp, prog_path);
        }
    }
}

/// Merges newer `.cbz`/`.pdf` chapter progress written by Find into AetherView's tracker.
/// Returns `true` if any chapter/folder entry changed.
pub fn merge_find_progress_into_tracker(
    tracker: &mut LibraryTracker,
    manga_roots: &[PathBuf],
) -> bool {
    let Some(prog_path) = find_progress_file() else {
        return false;
    };
    merge_find_progress_into_tracker_from(&prog_path, tracker, manga_roots)
}

pub fn merge_find_progress_into_tracker_with_works(
    tracker: &mut LibraryTracker,
    manga_roots: &[PathBuf],
    works: &[PathBuf],
) -> bool {
    let Some(prog_path) = find_progress_file() else {
        return false;
    };
    merge_find_progress_into_tracker_from_with_works(&prog_path, tracker, manga_roots, works)
}

pub fn merge_find_progress_into_tracker_from(
    prog_path: &Path,
    tracker: &mut LibraryTracker,
    manga_roots: &[PathBuf],
) -> bool {
    merge_find_progress_into_tracker_from_with_works(prog_path, tracker, manga_roots, &[])
}

pub fn merge_find_progress_into_tracker_from_with_works(
    prog_path: &Path,
    tracker: &mut LibraryTracker,
    manga_roots: &[PathBuf],
    works: &[PathBuf],
) -> bool {
    let Ok(raw) = fs::read_to_string(prog_path) else {
        return false;
    };
    let Ok(Value::Object(entries)) = serde_json::from_str::<Value>(&raw) else {
        return false;
    };

    let mut changed = false;
    for (file_str, val) in entries {
        let Some(obj) = val.as_object() else {
            continue;
        };
        let file_path = Path::new(&file_str);
        if !is_manga_chapter_ext(file_path) {
            continue;
        }
        let Some(parent) = file_path.parent() else {
            continue;
        };
        let folder_key = LibraryTracker::canonical_folder_key(parent);
        let under_root = is_under_root_or_work(parent, manga_roots, works);
        if !tracker.folders.contains_key(&folder_key) && !under_root {
            continue;
        }

        let find_updated = obj
            .get("updated_at")
            .and_then(Value::as_f64)
            .map(|f| f.max(0.0).round() as u64)
            .unwrap_or(0);
        let watched = obj.get("watched").and_then(Value::as_bool).unwrap_or(false);
        let total_pages = obj
            .get("total_pages")
            .and_then(Value::as_u64)
            .map(|u| u as usize)
            .or_else(|| {
                obj.get("duration")
                    .and_then(Value::as_f64)
                    .map(|d| d.max(0.0).round() as usize)
            })
            .unwrap_or(0);
        let page = obj
            .get("page")
            .and_then(Value::as_u64)
            .map(|u| u as usize)
            .or_else(|| {
                obj.get("position").and_then(Value::as_f64).map(|pos| {
                    let p1 = pos.max(0.0).round() as usize;
                    p1.saturating_sub(1)
                })
            })
            .unwrap_or(0);

        let folder = tracker.ensure_tracked_folder(parent);
        let ch_key = LibraryTracker::chapter_key(file_path);
        let should_update = match folder.chapters.get(&ch_key) {
            None => true,
            Some(existing) => find_updated > existing.updated_at,
        };
        if !should_update {
            continue;
        }

        let clamped_page = if total_pages > 0 {
            page.min(total_pages - 1)
        } else {
            page
        };
        let entry = folder.chapters.entry(ch_key.clone()).or_default();
        if entry.page != clamped_page
            || entry.total_pages != total_pages
            || entry.completed != watched
            || entry.updated_at != find_updated
        {
            entry.page = clamped_page;
            if total_pages > 0 {
                entry.total_pages = total_pages;
            }
            entry.completed = watched;
            entry.updated_at = find_updated;
            if find_updated >= folder.updated_at {
                folder.updated_at = find_updated;
                folder.last_chapter_key = Some(ch_key);
                folder.last_chapter_title = file_path
                    .file_stem()
                    .or_else(|| file_path.file_name())
                    .map(|s| s.to_string_lossy().to_string());
                folder.last_page = clamped_page;
                folder.last_total_pages = entry.total_pages;
            }
            changed = true;
        }
    }

    changed
}

/// Registers a parent library root folder (`"manga"` or `"novels"`) in Find's `config.json`.
/// Does nothing if Find is not installed (no existing `config.json`), keeping AetherView standalone.
pub fn add_library_root_to_find_config(root_dir: &Path, mode: &str) {
    let Some(cfg_path) = find_config_file() else {
        return;
    };
    if !cfg_path.is_file() {
        return;
    }
    add_library_root_to_find_config_at(&cfg_path, root_dir, mode);
}

/// Registers a manga root folder in Find's `config.json` (`media_libraries`) under `mode: "manga"`.
pub fn add_manga_root_to_find_config(root_dir: &Path) {
    add_library_root_to_find_config(root_dir, "manga");
}

pub fn add_manga_root_to_find_config_at(cfg_path: &Path, root_dir: &Path) {
    add_library_root_to_find_config_at(cfg_path, root_dir, "manga");
}

pub fn add_library_root_to_find_config_at(cfg_path: &Path, root_dir: &Path, mode_str: &str) {
    let Some(parent) = cfg_path.parent() else {
        return;
    };
    let _ = fs::create_dir_all(parent);
    let lock_path = cfg_path.with_extension("json.lock");
    #[cfg(unix)]
    let _guard = FlockGuard::lock(&lock_path);

    let mut root: Map<String, Value> = fs::read_to_string(cfg_path)
        .ok()
        .and_then(|s| serde_json::from_str::<Value>(&s).ok())
        .and_then(|v| v.as_object().cloned())
        .unwrap_or_default();

    let canon = fs::canonicalize(root_dir).unwrap_or_else(|_| root_dir.to_path_buf());
    let canon_str = canon.to_string_lossy().to_string();
    let folder_name = canon
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| if mode_str == "novels" { "Novels".into() } else { "Manga".into() });

    let mut libs = root
        .get("media_libraries")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();

    let exists = libs.iter().any(|item| {
        let Some(obj) = item.as_object() else {
            return false;
        };
        let mode = obj.get("mode").and_then(Value::as_str).unwrap_or("");
        if mode != mode_str {
            return false;
        }
        obj.get("path")
            .and_then(Value::as_str)
            .map(|p| {
                fs::canonicalize(p)
                    .unwrap_or_else(|_| PathBuf::from(p))
                    .to_string_lossy()
                    == canon_str
            })
            .unwrap_or(false)
    });

    if !exists {
        let mut entry = Map::new();
        entry.insert("name".into(), Value::from(folder_name));
        entry.insert("path".into(), Value::from(canon_str));
        entry.insert("mode".into(), Value::from(mode_str));
        libs.push(Value::Object(entry));
        root.insert("media_libraries".into(), Value::Array(libs));

        if let Ok(json) = serde_json::to_string_pretty(&Value::Object(root)) {
            let tmp = cfg_path.with_extension(format!("json.tmp.{}", std::process::id()));
            if fs::write(&tmp, json).is_ok() {
                let _ = fs::rename(&tmp, cfg_path);
            }
        }
    }
}

/// Removes a parent library root folder (`"manga"` or `"novels"`) from Find's `config.json`.
pub fn remove_library_root_from_find_config(root_dir: &Path, mode: &str) {
    let Some(cfg_path) = find_config_file() else {
        return;
    };
    remove_library_root_from_find_config_at(&cfg_path, root_dir, mode);
}

/// Removes a manga root folder from Find's `config.json` (`media_libraries`, strictly `mode == "manga"`).
pub fn remove_manga_root_from_find_config(root_dir: &Path) {
    remove_library_root_from_find_config(root_dir, "manga");
}

pub fn remove_manga_root_from_find_config_at(cfg_path: &Path, root_dir: &Path) {
    remove_library_root_from_find_config_at(cfg_path, root_dir, "manga");
}

pub fn remove_library_root_from_find_config_at(cfg_path: &Path, root_dir: &Path, mode_str: &str) {
    if !cfg_path.is_file() {
        return;
    }
    let lock_path = cfg_path.with_extension("json.lock");
    #[cfg(unix)]
    let _guard = FlockGuard::lock(&lock_path);

    let mut root: Map<String, Value> = fs::read_to_string(cfg_path)
        .ok()
        .and_then(|s| serde_json::from_str::<Value>(&s).ok())
        .and_then(|v| v.as_object().cloned())
        .unwrap_or_default();

    let Some(libs) = root.get("media_libraries").and_then(Value::as_array) else {
        return;
    };

    let canon = fs::canonicalize(root_dir).unwrap_or_else(|_| root_dir.to_path_buf());
    let canon_str = canon.to_string_lossy().to_string();

    let before_len = libs.len();
    let kept: Vec<Value> = libs
        .iter()
        .filter(|item| {
            let Some(obj) = item.as_object() else {
                return true;
            };
            let mode = obj.get("mode").and_then(Value::as_str).unwrap_or("");
            if mode != mode_str {
                return true;
            }
            let p_match = obj
                .get("path")
                .and_then(Value::as_str)
                .map(|p| {
                    fs::canonicalize(p)
                        .unwrap_or_else(|_| PathBuf::from(p))
                        .to_string_lossy()
                        == canon_str
                })
                .unwrap_or(false);
            !p_match
        })
        .cloned()
        .collect();

    if kept.len() != before_len {
        root.insert("media_libraries".into(), Value::Array(kept));
        if let Ok(json) = serde_json::to_string_pretty(&Value::Object(root)) {
            let tmp = cfg_path.with_extension(format!("json.tmp.{}", std::process::id()));
            if fs::write(&tmp, json).is_ok() {
                let _ = fs::rename(&tmp, cfg_path);
            }
        }
    }
}

/// Loads Find's `favorites` list and `media_hub_hidden` map as canonical path sets.
pub fn load_find_favorites_and_hidden() -> (HashSet<String>, HashSet<String>) {
    let Some(cfg_path) = find_config_file() else {
        return (HashSet::new(), HashSet::new());
    };
    load_find_favorites_and_hidden_from(&cfg_path)
}

pub fn load_find_favorites_and_hidden_from(cfg_path: &Path) -> (HashSet<String>, HashSet<String>) {
    let mut favs = HashSet::new();
    let mut hidden = HashSet::new();
    let Ok(raw) = fs::read_to_string(cfg_path) else {
        return (favs, hidden);
    };
    let Ok(val) = serde_json::from_str::<Value>(&raw) else {
        return (favs, hidden);
    };

    if let Some(arr) = val.get("favorites").and_then(Value::as_array) {
        for item in arr {
            if let Some(p_str) = item.get("path").and_then(Value::as_str) {
                if !p_str.is_empty() {
                    let canon = fs::canonicalize(p_str)
                        .unwrap_or_else(|_| PathBuf::from(p_str))
                        .to_string_lossy()
                        .to_string();
                    favs.insert(canon);
                }
            }
        }
    }

    if let Some(obj) = val.get("media_hub_hidden").and_then(Value::as_object) {
        for (k, v) in obj {
            let active = match v {
                Value::Bool(b) => *b,
                Value::Number(n) => n.as_f64().unwrap_or(0.0) > 0.0,
                Value::String(s) => !s.is_empty(),
                _ => false,
            };
            if active {
                let canon = fs::canonicalize(k)
                    .unwrap_or_else(|_| PathBuf::from(k))
                    .to_string_lossy()
                    .to_string();
                hidden.insert(canon);
            }
        }
    }

    (favs, hidden)
}

/// Toggles a file or folder in Find's `favorites` list atomically under `flock`.
/// Returns `true` if the path is now favorited, `false` if removed.
pub fn toggle_find_favorite(path: &Path) -> bool {
    let Some(cfg_path) = find_config_file() else {
        return false;
    };
    toggle_find_favorite_at(&cfg_path, path)
}

pub fn toggle_find_favorite_at(cfg_path: &Path, path: &Path) -> bool {
    let Some(parent) = cfg_path.parent() else {
        return false;
    };
    let _ = fs::create_dir_all(parent);
    let lock_path = cfg_path.with_extension("json.lock");
    #[cfg(unix)]
    let _guard = FlockGuard::lock(&lock_path);

    let mut root: Map<String, Value> = fs::read_to_string(cfg_path)
        .ok()
        .and_then(|s| serde_json::from_str::<Value>(&s).ok())
        .and_then(|v| v.as_object().cloned())
        .unwrap_or_default();

    let canon = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let canon_str = canon.to_string_lossy().to_string();
    let display_name = canon
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| canon_str.clone());

    let mut favs = root
        .get("favorites")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();

    let before_len = favs.len();
    favs.retain(|item| {
        item.get("path")
            .and_then(Value::as_str)
            .map(|p| {
                fs::canonicalize(p)
                    .unwrap_or_else(|_| PathBuf::from(p))
                    .to_string_lossy()
                    != canon_str
            })
            .unwrap_or(true)
    });

    let now_fav = if favs.len() < before_len {
        false
    } else {
        let mut entry = Map::new();
        entry.insert("name".into(), Value::from(display_name));
        entry.insert("path".into(), Value::from(canon_str));
        favs.push(Value::Object(entry));
        true
    };

    root.insert("favorites".into(), Value::Array(favs));
    if let Ok(json) = serde_json::to_string_pretty(&Value::Object(root)) {
        let tmp = cfg_path.with_extension(format!("json.tmp.{}", std::process::id()));
        if fs::write(&tmp, json).is_ok() {
            let _ = fs::rename(&tmp, cfg_path);
        }
    }
    now_fav
}

/// Sets or clears a path in Find's `media_hub_hidden` map atomically under `flock`.
pub fn set_find_hidden(path: &Path, hidden: bool) {
    let Some(cfg_path) = find_config_file() else {
        return;
    };
    set_find_hidden_at(&cfg_path, path, hidden);
}

pub fn set_find_hidden_at(cfg_path: &Path, path: &Path, hidden: bool) {
    let Some(parent) = cfg_path.parent() else {
        return;
    };
    let _ = fs::create_dir_all(parent);
    let lock_path = cfg_path.with_extension("json.lock");
    #[cfg(unix)]
    let _guard = FlockGuard::lock(&lock_path);

    let mut root: Map<String, Value> = fs::read_to_string(cfg_path)
        .ok()
        .and_then(|s| serde_json::from_str::<Value>(&s).ok())
        .and_then(|v| v.as_object().cloned())
        .unwrap_or_default();

    let canon = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let canon_str = canon.to_string_lossy().to_string();

    let mut map = root
        .get("media_hub_hidden")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();

    if hidden {
        map.insert(canon_str, Value::Bool(true));
    } else {
        map.remove(&canon_str);
        map.remove(&path.to_string_lossy().to_string());
    }

    root.insert("media_hub_hidden".into(), Value::Object(map));
    if let Ok(json) = serde_json::to_string_pretty(&Value::Object(root)) {
        let tmp = cfg_path.with_extension(format!("json.tmp.{}", std::process::id()));
        if fs::write(&tmp, json).is_ok() {
            let _ = fs::rename(&tmp, cfg_path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn find_sync_roundtrip_and_merge() {
        let tmp = std::env::temp_dir().join(format!("aether_find_sync_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        let manga_root = tmp.join("Manga");
        let work_dir = manga_root.join("Pandora Hearts");
        fs::create_dir_all(&work_dir).unwrap();
        let ch1 = work_dir.join("Ch 01.cbz");
        let ch2 = work_dir.join("Ch 02.pdf");
        let poster = work_dir.join("poster.png");
        fs::write(&ch1, b"cbz").unwrap();
        fs::write(&ch2, b"pdf").unwrap();
        fs::write(&poster, b"png").unwrap();

        let cfg_path = tmp.join("config.json");
        let prog_path = tmp.join("media_progress.json");

        let cfg_json = serde_json::json!({
            "media_libraries": [
                { "name": "Anime", "path": "/tmp/anime", "mode": "series" },
                { "name": "Manga", "path": manga_root.to_string_lossy(), "mode": "manga" }
            ],
            "manga_custom_posters": {
                work_dir.to_string_lossy().to_string(): poster.to_string_lossy().to_string()
            }
        });
        fs::write(&cfg_path, serde_json::to_string_pretty(&cfg_json).unwrap()).unwrap();

        let find_cfg = load_find_manga_config_from(&cfg_path);
        assert_eq!(find_cfg.manga_roots.len(), 1);
        assert!(is_under_manga_root(&work_dir, &find_cfg.manga_roots));
        assert_eq!(find_cfg.custom_posters.len(), 1);

        // Preserve unrelated video entry in media_progress.json
        let initial_prog = serde_json::json!({
            "/tmp/anime/Show/ep01.mkv": {
                "position": 120.0,
                "duration": 1400.0,
                "progress": 0.085,
                "watched": false,
                "updated_at": 100.0
            }
        });
        fs::write(&prog_path, serde_json::to_string_pretty(&initial_prog).unwrap()).unwrap();

        sync_chapter_progress_to_find_at(&prog_path, &ch1, 9, 20, false, 500);
        sync_chapter_progress_to_find_at(&prog_path, &ch2, 29, 30, true, 600);

        let after: Value = serde_json::from_str(&fs::read_to_string(&prog_path).unwrap()).unwrap();
        assert!(after.get("/tmp/anime/Show/ep01.mkv").is_some());

        let ch1_canon = fs::canonicalize(&ch1).unwrap().to_string_lossy().to_string();
        assert_eq!(after[&ch1_canon]["watched"], Value::Bool(false));
        assert_eq!(after[&ch1_canon]["page"], Value::from(9));
        assert_eq!(after[&ch1_canon]["total_pages"], Value::from(20));

        let ch2_canon = fs::canonicalize(&ch2).unwrap().to_string_lossy().to_string();
        assert_eq!(after[&ch2_canon]["watched"], Value::Bool(true));
        assert_eq!(after[&ch2_canon]["progress"], Value::from(1.0));

        // Merge back into a fresh tracker
        let mut tracker = LibraryTracker::default();
        assert!(merge_find_progress_into_tracker_from(
            &prog_path,
            &mut tracker,
            &find_cfg.manga_roots
        ));
        assert!(tracker.is_folder_tracked(&work_dir));
        assert_eq!(tracker.chapter_progress(&work_dir, &ch1).unwrap().page, 9);
        assert!(tracker.chapter_progress(&work_dir, &ch2).unwrap().completed);

        // Add / dedup / remove manga root in Find config without disturbing series libraries
        let extra_manga = tmp.join("ExtraManga");
        fs::create_dir_all(&extra_manga).unwrap();
        add_manga_root_to_find_config_at(&cfg_path, &extra_manga);
        add_manga_root_to_find_config_at(&cfg_path, &extra_manga);
        let after_add = load_find_manga_config_from(&cfg_path);
        assert_eq!(after_add.manga_roots.len(), 2);

        remove_manga_root_from_find_config_at(&cfg_path, &extra_manga);
        let after_rm = load_find_manga_config_from(&cfg_path);
        assert_eq!(after_rm.manga_roots.len(), 1);
        let raw_cfg: Value = serde_json::from_str(&fs::read_to_string(&cfg_path).unwrap()).unwrap();
        assert_eq!(raw_cfg["media_libraries"].as_array().unwrap().len(), 2);

        // Favorite toggle & hide/unhide roundtrip without disturbing media_libraries
        assert!(toggle_find_favorite_at(&cfg_path, &work_dir));
        let (favs, hid) = load_find_favorites_and_hidden_from(&cfg_path);
        assert!(favs.contains(&fs::canonicalize(&work_dir).unwrap().to_string_lossy().to_string()));
        assert!(hid.is_empty());

        set_find_hidden_at(&cfg_path, &ch1, true);
        let (_, hid2) = load_find_favorites_and_hidden_from(&cfg_path);
        assert!(hid2.contains(&fs::canonicalize(&ch1).unwrap().to_string_lossy().to_string()));

        set_find_hidden_at(&cfg_path, &ch1, false);
        assert!(!toggle_find_favorite_at(&cfg_path, &work_dir));
        let (favs3, hid3) = load_find_favorites_and_hidden_from(&cfg_path);
        assert!(favs3.is_empty());
        assert!(hid3.is_empty());

        let _ = fs::remove_dir_all(&tmp);
    }
}
