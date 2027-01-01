use crate::config::AppConfig;
use crate::find_sync::{find_config_file, find_progress_file, FindMangaConfig};
use crate::tracking::{current_unix_secs, LibraryTracker, TrackedFolder};
use serde_json::{Map, Value};
use std::collections::{HashMap, HashSet};
use std::fs::{self, OpenOptions};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct MigrationRootInfo {
    pub old_path: PathBuf,
    pub exists: bool,
    pub kind_label: String,
    pub tracked_folders: usize,
    pub tracked_chapters: usize,
}

#[derive(Debug, Clone, Default)]
pub struct MigrationReport {
    pub remapped_folders: usize,
    pub remapped_chapters: usize,
    pub remapped_history: usize,
    pub remapped_find_entries: usize,
    pub backup_path: String,
}

#[cfg(unix)]
struct FlockGuard {
    _file: fs::File,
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

fn norm_path_str(p: &Path) -> String {
    let s = p.to_string_lossy().replace('\\', "/");
    let trimmed = s.trim_end_matches('/');
    if trimmed.is_empty() {
        "/".to_string()
    } else {
        trimmed.to_string()
    }
}

fn is_same_or_under(path_str: &str, root_str: &str) -> bool {
    if path_str == root_str {
        return true;
    }
    path_str
        .strip_prefix(root_str)
        .map(|rest| rest.starts_with('/'))
        .unwrap_or(false)
}

fn strip_root_prefix<'a>(path_str: &'a str, root_str: &str) -> Option<&'a str> {
    if path_str == root_str {
        return Some("");
    }
    let rest = path_str.strip_prefix(root_str)?;
    rest.strip_prefix('/')
}

fn count_tracker_under(tracker: &LibraryTracker, root_norm: &str) -> (usize, usize) {
    let mut folders = 0usize;
    let mut chapters = 0usize;
    for (k, tf) in &tracker.folders {
        let kn = norm_path_str(Path::new(k));
        let fn_ = norm_path_str(Path::new(&tf.folder_path));
        if is_same_or_under(&kn, root_norm) || is_same_or_under(&fn_, root_norm) {
            folders += 1;
            chapters += tf.chapters.len();
        }
    }
    (folders, chapters)
}

/// Discovers all known library roots, single works, and any orphaned tracked parent folders
/// so the user can manually relocate progress safely after moving a drive or media folder.
/// Never modifies or deletes any missing entries automatically.
pub fn discover_migration_roots(
    config: &AppConfig,
    tracker: &LibraryTracker,
    find_cfg: &FindMangaConfig,
) -> Vec<MigrationRootInfo> {
    let mut seen: HashSet<String> = HashSet::new();
    let mut out: Vec<MigrationRootInfo> = Vec::new();

    let push_root = |seen: &mut HashSet<String>, out: &mut Vec<MigrationRootInfo>, p: &Path, label: &str| {
        let key = norm_path_str(p);
        if key == "/" || !seen.insert(key.clone()) {
            return;
        }
        let (tracked_folders, tracked_chapters) = count_tracker_under(tracker, &key);
        out.push(MigrationRootInfo {
            old_path: p.to_path_buf(),
            exists: p.is_dir(),
            kind_label: label.to_string(),
            tracked_folders,
            tracked_chapters,
        });
    };

    for p in &config.manga_root_folders {
        push_root(&mut seen, &mut out, p, "Manga Root");
    }
    for p in &find_cfg.manga_roots {
        push_root(&mut seen, &mut out, p, "Manga Root (Find)");
    }
    for p in &config.novel_root_folders {
        push_root(&mut seen, &mut out, p, "Novels Root");
    }
    for p in &find_cfg.novel_roots {
        push_root(&mut seen, &mut out, p, "Novels Root (Find)");
    }
    for p in &config.manga_work_folders {
        push_root(&mut seen, &mut out, p, "Manga Work");
    }
    for p in &config.novel_work_folders {
        push_root(&mut seen, &mut out, p, "Novel Work");
    }

    // Group orphaned tracked folders (not under any already-listed root) by their parent folder
    // if multiple share a parent, or show the individual folder otherwise.
    let mut orphan_by_parent: HashMap<String, Vec<PathBuf>> = HashMap::new();
    let mut single_orphans: Vec<PathBuf> = Vec::new();
    for tf in tracker.folders.values() {
        let tp = Path::new(&tf.folder_path);
        let tn = norm_path_str(tp);
        if seen.iter().any(|r| is_same_or_under(&tn, r)) {
            continue;
        }
        if !tp.exists() {
            if let Some(parent) = tp.parent() {
                orphan_by_parent
                    .entry(norm_path_str(parent))
                    .or_default()
                    .push(tp.to_path_buf());
            } else {
                single_orphans.push(tp.to_path_buf());
            }
        }
    }
    for tp in single_orphans {
        push_root(&mut seen, &mut out, &tp, "Tracked Folder");
    }
    for (parent_str, children) in orphan_by_parent {
        if children.len() >= 2 {
            push_root(&mut seen, &mut out, Path::new(&parent_str), "Orphaned Root");
        } else if let Some(child) = children.first() {
            push_root(&mut seen, &mut out, child, "Tracked Folder");
        }
    }

    out.sort_by(|a, b| {
        a.exists
            .cmp(&b.exists)
            .then_with(|| b.tracked_chapters.cmp(&a.tracked_chapters))
            .then_with(|| a.old_path.cmp(&b.old_path))
    });
    out
}

struct TargetIndex {
    root: PathBuf,
    dir_rel: HashMap<String, PathBuf>,
    dir_by_parent_name: HashMap<(String, String), Vec<PathBuf>>,
    dir_by_name: HashMap<String, Vec<PathBuf>>,
    file_rel: HashMap<String, PathBuf>,
    file_by_parent_name: HashMap<(String, String), Vec<PathBuf>>,
    file_by_name: HashMap<String, Vec<PathBuf>>,
}

impl TargetIndex {
    fn build(root: &Path, max_depth: usize) -> Self {
        let canon_root = fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
        let mut idx = Self {
            root: canon_root.clone(),
            dir_rel: HashMap::new(),
            dir_by_parent_name: HashMap::new(),
            dir_by_name: HashMap::new(),
            file_rel: HashMap::new(),
            file_by_parent_name: HashMap::new(),
            file_by_name: HashMap::new(),
        };
        idx.dir_rel.insert(String::new(), canon_root.clone());
        Self::walk(&canon_root, &canon_root, max_depth, &mut idx);
        idx
    }

    fn walk(base: &Path, cur: &Path, depth: usize, idx: &mut Self) {
        let Ok(rd) = fs::read_dir(cur) else {
            return;
        };
        for entry in rd.filter_map(Result::ok) {
            let p = entry.path();
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with('.') {
                continue;
            }
            let Ok(rel) = p.strip_prefix(base) else {
                continue;
            };
            let rel_str = rel.to_string_lossy().replace('\\', "/");
            let parent_name = p
                .parent()
                .and_then(|pp| pp.file_name())
                .map(|s| s.to_string_lossy().to_lowercase())
                .unwrap_or_default();
            let name_lc = name.to_lowercase();

            if p.is_dir() {
                idx.dir_rel.insert(rel_str, p.clone());
                idx.dir_by_parent_name
                    .entry((parent_name, name_lc.clone()))
                    .or_default()
                    .push(p.clone());
                idx.dir_by_name.entry(name_lc).or_default().push(p.clone());
                if depth > 0 {
                    Self::walk(base, &p, depth - 1, idx);
                }
            } else if p.is_file() {
                idx.file_rel.insert(rel_str, p.clone());
                idx.file_by_parent_name
                    .entry((parent_name, name_lc.clone()))
                    .or_default()
                    .push(p.clone());
                idx.file_by_name.entry(name_lc).or_default().push(p);
            }
        }
    }

    fn resolve_dir(&self, old_path: &Path, old_root_norm: &str) -> Option<PathBuf> {
        let old_norm = norm_path_str(old_path);
        let rel = strip_root_prefix(&old_norm, old_root_norm)?;
        if rel.is_empty() {
            return Some(self.root.clone());
        }
        if let Some(exact) = self.dir_rel.get(rel) {
            return Some(exact.clone());
        }
        let name_lc = old_path.file_name()?.to_string_lossy().to_lowercase();
        let parent_lc = old_path
            .parent()
            .and_then(|p| p.file_name())
            .map(|s| s.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        if let Some(cands) = self.dir_by_parent_name.get(&(parent_lc, name_lc.clone())) {
            if cands.len() == 1 {
                return Some(cands[0].clone());
            }
        }
        if let Some(cands) = self.dir_by_name.get(&name_lc) {
            if cands.len() == 1 {
                return Some(cands[0].clone());
            }
        }
        None
    }

    fn resolve_file(&self, old_path: &Path, old_root_norm: &str) -> Option<PathBuf> {
        let old_norm = norm_path_str(old_path);
        let rel = strip_root_prefix(&old_norm, old_root_norm)?;
        if let Some(exact) = self.file_rel.get(rel) {
            return Some(exact.clone());
        }
        let name_lc = old_path.file_name()?.to_string_lossy().to_lowercase();
        let parent_lc = old_path
            .parent()
            .and_then(|p| p.file_name())
            .map(|s| s.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        if let Some(cands) = self.file_by_parent_name.get(&(parent_lc, name_lc.clone())) {
            if cands.len() == 1 {
                return Some(cands[0].clone());
            }
        }
        if let Some(cands) = self.file_by_name.get(&name_lc) {
            if cands.len() == 1 {
                return Some(cands[0].clone());
            }
        }
        None
    }
}

fn backup_file_if_exists(path: &Path, ts: u64) -> Option<PathBuf> {
    if !path.is_file() {
        return None;
    }
    let bak_name = format!(
        "{}.pre_migrate_{}.bak",
        path.file_name()?.to_string_lossy(),
        ts
    );
    let bak = path.with_file_name(bak_name);
    fs::copy(path, &bak).ok()?;
    Some(bak)
}

fn merge_tracked_folder(dst: &mut TrackedFolder, src: TrackedFolder) {
    dst.tracked |= src.tracked;
    dst.pinned |= src.pinned;
    if dst.saved_zoom.is_none() {
        dst.saved_zoom = src.saved_zoom;
    }
    if src.updated_at > dst.updated_at {
        dst.updated_at = src.updated_at;
        dst.last_chapter_key = src.last_chapter_key;
        dst.last_chapter_title = src.last_chapter_title;
        dst.last_page = src.last_page;
        dst.last_total_pages = src.last_total_pages;
    }
    dst.cached_total_chapters = dst.cached_total_chapters.max(src.cached_total_chapters);
    for (ck, old_ch) in src.chapters {
        let entry = dst.chapters.entry(ck).or_default();
        entry.completed |= old_ch.completed;
        if old_ch.updated_at >= entry.updated_at {
            entry.page = old_ch.page;
            if old_ch.total_pages > 0 {
                entry.total_pages = old_ch.total_pages;
            }
            entry.updated_at = old_ch.updated_at;
        }
    }
}

/// Safely migrates progress from `old_root` to `new_root` across AetherView (`config.toml`,
/// `library_tracker.json`) and Find (`media_progress.json`, `config.json`) if present.
/// Creates timestamped `.bak` backups before mutating any file on disk.
pub fn migrate_root_progress(
    old_root: &Path,
    new_root: &Path,
    config: &mut AppConfig,
    tracker: &mut LibraryTracker,
) -> Result<MigrationReport, String> {
    let find_cfg = find_config_file();
    let find_prog = find_progress_file();
    let tracker_path = LibraryTracker::storage_path();
    let config_path = AppConfig::config_file_path();
    let report = migrate_root_progress_core(
        old_root,
        new_root,
        config,
        tracker,
        Some(&tracker_path),
        Some(&config_path),
        find_cfg.as_deref(),
        find_prog.as_deref(),
    )?;
    tracker.save().map_err(|e| e.to_string())?;
    config.save().map_err(|e| e.to_string())?;
    Ok(report)
}

#[allow(clippy::too_many_arguments)]
pub fn migrate_root_progress_core(
    old_root: &Path,
    new_root: &Path,
    config: &mut AppConfig,
    tracker: &mut LibraryTracker,
    tracker_backup_src: Option<&Path>,
    config_backup_src: Option<&Path>,
    find_cfg_path: Option<&Path>,
    find_prog_path: Option<&Path>,
) -> Result<MigrationReport, String> {
    if !new_root.is_dir() {
        return Err("Selected destination folder does not exist.".into());
    }
    let old_norm = norm_path_str(old_root);
    let canon_new = fs::canonicalize(new_root).unwrap_or_else(|_| new_root.to_path_buf());
    let new_norm = norm_path_str(&canon_new);
    if old_norm == new_norm {
        return Err("Old and new folder paths are identical.".into());
    }

    let ts = current_unix_secs();
    let mut backup_notes = Vec::new();
    for p in [
        tracker_backup_src,
        config_backup_src,
        find_prog_path,
        find_cfg_path,
    ]
    .into_iter()
    .flatten()
    {
        if let Some(bak) = backup_file_if_exists(p, ts) {
            backup_notes.push(bak.to_string_lossy().to_string());
        }
    }

    let index = TargetIndex::build(&canon_new, 6);
    let mut report = MigrationReport {
        backup_path: backup_notes.join(", "),
        ..Default::default()
    };

    // 1. Remap AetherView tracker.folders
    let old_keys: Vec<String> = tracker.folders.keys().cloned().collect();
    let mut moved_entries: Vec<(String, String, TrackedFolder)> = Vec::new();
    for k in old_keys {
        let Some(tf) = tracker.folders.get(&k) else {
            continue;
        };
        let kn = norm_path_str(Path::new(&k));
        let fn_ = norm_path_str(Path::new(&tf.folder_path));
        if !is_same_or_under(&kn, &old_norm) && !is_same_or_under(&fn_, &old_norm) {
            continue;
        }
        let target_dir = index
            .resolve_dir(Path::new(&tf.folder_path), &old_norm)
            .or_else(|| {
                strip_root_prefix(&fn_, &old_norm).map(|rel| {
                    if rel.is_empty() {
                        canon_new.clone()
                    } else {
                        canon_new.join(rel)
                    }
                })
            });
        if let Some(new_dir) = target_dir {
            let new_key = fs::canonicalize(&new_dir)
                .unwrap_or_else(|_| new_dir.clone())
                .to_string_lossy()
                .to_string();
            if new_key != k {
                if let Some(mut old_tf) = tracker.folders.remove(&k) {
                    report.remapped_folders += 1;
                    report.remapped_chapters += old_tf.chapters.len();
                    old_tf.folder_path = new_key.clone();
                    moved_entries.push((k, new_key, old_tf));
                }
            }
        }
    }
    for (_, new_key, old_tf) in moved_entries {
        if let Some(existing) = tracker.folders.get_mut(&new_key) {
            merge_tracked_folder(existing, old_tf);
        } else {
            tracker.folders.insert(new_key, old_tf);
        }
    }

    // 2. Remap AetherView tracker.history
    for h in &mut tracker.history {
        let fk_norm = norm_path_str(Path::new(&h.folder_key));
        let cp_norm = norm_path_str(Path::new(&h.chapter_path));
        let mut changed = false;
        if is_same_or_under(&fk_norm, &old_norm) {
            if let Some(new_dir) = index.resolve_dir(Path::new(&h.folder_key), &old_norm) {
                h.folder_key = new_dir.to_string_lossy().to_string();
                changed = true;
            }
        }
        if is_same_or_under(&cp_norm, &old_norm) {
            if let Some(new_file) = index.resolve_file(Path::new(&h.chapter_path), &old_norm) {
                h.chapter_path = new_file.to_string_lossy().to_string();
                changed = true;
            } else if let Some(rel) = strip_root_prefix(&cp_norm, &old_norm) {
                h.chapter_path = canon_new.join(rel).to_string_lossy().to_string();
                changed = true;
            }
        }
        if changed {
            report.remapped_history += 1;
        }
    }

    // 3. Remap AetherView config lists, bookmarks, and zooms
    let remap_vec = |vec: &mut Vec<PathBuf>| {
        let mut out = Vec::with_capacity(vec.len());
        for p in vec.drain(..) {
            let pn = norm_path_str(&p);
            let mapped = if is_same_or_under(&pn, &old_norm) {
                index
                    .resolve_dir(&p, &old_norm)
                    .or_else(|| {
                        strip_root_prefix(&pn, &old_norm).map(|rel| {
                            if rel.is_empty() {
                                canon_new.clone()
                            } else {
                                canon_new.join(rel)
                            }
                        })
                    })
                    .unwrap_or(p)
            } else {
                p
            };
            if !out.contains(&mapped) {
                out.push(mapped);
            }
        }
        *vec = out;
    };
    remap_vec(&mut config.manga_root_folders);
    remap_vec(&mut config.novel_root_folders);
    remap_vec(&mut config.manga_work_folders);
    remap_vec(&mut config.novel_work_folders);

    let old_bm = std::mem::take(&mut config.document_bookmarks);
    for (k, v) in old_bm {
        let kn = norm_path_str(Path::new(&k));
        let nk = if is_same_or_under(&kn, &old_norm) {
            index
                .resolve_file(Path::new(&k), &old_norm)
                .map(|p| p.to_string_lossy().to_string())
                .unwrap_or_else(|| {
                    strip_root_prefix(&kn, &old_norm)
                        .map(|rel| canon_new.join(rel).to_string_lossy().to_string())
                        .unwrap_or(k)
                })
        } else {
            k
        };
        config.document_bookmarks.insert(nk, v);
    }

    let old_zm = std::mem::take(&mut config.document_zooms);
    for (k, v) in old_zm {
        let kn = norm_path_str(Path::new(&k));
        let nk = if is_same_or_under(&kn, &old_norm) {
            index
                .resolve_file(Path::new(&k), &old_norm)
                .map(|p| p.to_string_lossy().to_string())
                .unwrap_or_else(|| {
                    strip_root_prefix(&kn, &old_norm)
                        .map(|rel| canon_new.join(rel).to_string_lossy().to_string())
                        .unwrap_or(k)
                })
        } else {
            k
        };
        config.document_zooms.insert(nk, v);
    }

    // 4. Remap Find's media_progress.json (if present)
    if let Some(prog_path) = find_prog_path.filter(|p| p.is_file()) {
        let lock_path = prog_path.with_extension("json.lock");
        #[cfg(unix)]
        let _guard = FlockGuard::lock(&lock_path);
        if let Ok(raw) = fs::read_to_string(prog_path) {
            if let Ok(Value::Object(map)) = serde_json::from_str::<Value>(&raw) {
                let mut new_map = Map::new();
                let mut changed = false;
                for (k, v) in map {
                    let kn = norm_path_str(Path::new(&k));
                    if is_same_or_under(&kn, &old_norm) {
                        let resolved = index
                            .resolve_file(Path::new(&k), &old_norm)
                            .or_else(|| index.resolve_dir(Path::new(&k), &old_norm))
                            .unwrap_or_else(|| {
                                strip_root_prefix(&kn, &old_norm)
                                    .map(|rel| canon_new.join(rel))
                                    .unwrap_or_else(|| PathBuf::from(&k))
                            });
                        let nk = resolved.to_string_lossy().to_string();
                        if nk != k {
                            changed = true;
                            report.remapped_find_entries += 1;
                        }
                        if let Some(existing) = new_map.get(&nk) {
                            let old_ts = v
                                .get("updated_at")
                                .and_then(Value::as_f64)
                                .unwrap_or(0.0);
                            let ex_ts = existing
                                .get("updated_at")
                                .and_then(Value::as_f64)
                                .unwrap_or(0.0);
                            if old_ts >= ex_ts {
                                new_map.insert(nk, v);
                            }
                        } else {
                            new_map.insert(nk, v);
                        }
                    } else {
                        new_map.insert(k, v);
                    }
                }
                if changed {
                    if let Ok(json) = serde_json::to_string_pretty(&Value::Object(new_map)) {
                        let tmp =
                            prog_path.with_extension(format!("json.tmp.{}", std::process::id()));
                        if fs::write(&tmp, json).is_ok() {
                            let _ = fs::rename(&tmp, prog_path);
                        }
                    }
                }
            }
        }
    }

    // 5. Remap Find's config.json (if present)
    if let Some(cfg_path) = find_cfg_path.filter(|p| p.is_file()) {
        let lock_path = cfg_path.with_extension("json.lock");
        #[cfg(unix)]
        let _guard = FlockGuard::lock(&lock_path);
        if let Ok(raw) = fs::read_to_string(cfg_path) {
            if let Ok(Value::Object(mut root)) = serde_json::from_str::<Value>(&raw) {
                let mut changed = false;
                let remap_path_str = |s: &str| -> (String, bool) {
                    let sn = norm_path_str(Path::new(s));
                    if !is_same_or_under(&sn, &old_norm) {
                        return (s.to_string(), false);
                    }
                    let resolved = index
                        .resolve_dir(Path::new(s), &old_norm)
                        .or_else(|| index.resolve_file(Path::new(s), &old_norm))
                        .unwrap_or_else(|| {
                            strip_root_prefix(&sn, &old_norm)
                                .map(|rel| {
                                    if rel.is_empty() {
                                        canon_new.clone()
                                    } else {
                                        canon_new.join(rel)
                                    }
                                })
                                .unwrap_or_else(|| PathBuf::from(s))
                        });
                    let ns = resolved.to_string_lossy().to_string();
                    (ns.clone(), ns != s)
                };

                if let Some(Value::Array(libs)) = root.get_mut("media_libraries") {
                    for item in libs.iter_mut() {
                        if let Some(obj) = item.as_object_mut() {
                            if let Some(Value::String(p)) = obj.get("path") {
                                let (np, ch) = remap_path_str(p);
                                if ch {
                                    obj.insert("path".into(), Value::String(np));
                                    changed = true;
                                }
                            }
                        }
                    }
                }
                if let Some(Value::Array(favs)) = root.get_mut("favorites") {
                    for item in favs.iter_mut() {
                        if let Some(obj) = item.as_object_mut() {
                            if let Some(Value::String(p)) = obj.get("path") {
                                let (np, ch) = remap_path_str(p);
                                if ch {
                                    obj.insert("path".into(), Value::String(np));
                                    changed = true;
                                }
                            }
                        }
                    }
                }
                for map_key in ["manga_custom_posters", "media_hub_hidden"] {
                    if let Some(Value::Object(m)) = root.get_mut(map_key) {
                        let old = std::mem::take(m);
                        for (k, v) in old {
                            let (nk, ch) = remap_path_str(&k);
                            if ch {
                                changed = true;
                            }
                            let nv = if let Value::String(vs) = v {
                                let (nvs, ch2) = remap_path_str(&vs);
                                if ch2 {
                                    changed = true;
                                }
                                Value::String(nvs)
                            } else {
                                v
                            };
                            m.insert(nk, nv);
                        }
                    }
                }
                if changed {
                    if let Ok(json) = serde_json::to_string_pretty(&Value::Object(root)) {
                        let tmp =
                            cfg_path.with_extension(format!("json.tmp.{}", std::process::id()));
                        if fs::write(&tmp, json).is_ok() {
                            let _ = fs::rename(&tmp, cfg_path);
                        }
                    }
                }
            }
        }
    }

    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrate_root_remaps_tracker_config_history_and_find_without_corruption() {
        let tmp = std::env::temp_dir().join(format!("aether_migrate_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        let old_root = tmp.join("OldDisk/Media");
        let new_root = tmp.join("NewDisk/Media");
        let new_work = new_root.join("Pandora Hearts");
        fs::create_dir_all(&new_work).unwrap();
        let new_ch1 = new_work.join("Ch 01.cbz");
        fs::write(&new_ch1, b"cbz").unwrap();

        let old_work = old_root.join("Pandora Hearts");
        let old_ch1 = old_work.join("Ch 01.cbz");

        let mut cfg = AppConfig::default();
        cfg.manga_root_folders.push(old_root.clone());
        cfg.save_bookmark(&old_ch1, 14);
        cfg.save_zoom(&old_ch1, 1.35);

        let mut tracker = LibraryTracker::default();
        let old_key = old_work.to_string_lossy().to_string();
        let mut tf = TrackedFolder {
            folder_path: old_key.clone(),
            display_name: "Pandora Hearts".into(),
            tracked: true,
            pinned: true,
            last_chapter_key: Some("Ch 01.cbz".into()),
            last_page: 14,
            last_total_pages: 42,
            updated_at: 1000,
            ..Default::default()
        };
        tf.chapters.insert(
            "Ch 01.cbz".into(),
            crate::tracking::ChapterProgress {
                page: 14,
                total_pages: 42,
                completed: false,
                updated_at: 1000,
                device: None,
                is_peek: false,
            },
        );
        tracker.folders.insert(old_key.clone(), tf);
        tracker.history.push(crate::tracking::ReadingHistoryEntry {
            folder_key: old_key,
            folder_name: "Pandora Hearts".into(),
            chapter_key: "Ch 01.cbz".into(),
            chapter_title: "Ch 01".into(),
            chapter_path: old_ch1.to_string_lossy().to_string(),
            page: 14,
            total_pages: 42,
            completed: false,
            read_at: 1000,
            thumb_file: None,
            device: None,
            ..Default::default()
        });

        let find_cfg = tmp.join("find_config.json");
        let find_prog = tmp.join("media_progress.json");
        fs::write(
            &find_cfg,
            serde_json::json!({
                "media_libraries": [
                    { "name": "Media", "path": old_root.to_string_lossy(), "mode": "manga" },
                    { "name": "Unrelated", "path": "/tmp/other_anime", "mode": "series" }
                ]
            })
            .to_string(),
        )
        .unwrap();
        fs::write(
            &find_prog,
            serde_json::json!({
                old_ch1.to_string_lossy().to_string(): { "watched": false, "page": 14, "total_pages": 42, "updated_at": 1000.0 },
                "/tmp/other_anime/ep1.mkv": { "watched": true, "position": 1400.0, "duration": 1400.0, "updated_at": 900.0 }
            })
            .to_string(),
        )
        .unwrap();

        let report = migrate_root_progress_core(
            &old_root,
            &new_root,
            &mut cfg,
            &mut tracker,
            None,
            None,
            Some(&find_cfg),
            Some(&find_prog),
        )
        .unwrap();
        assert_eq!(report.remapped_folders, 1);
        assert_eq!(report.remapped_chapters, 1);
        assert_eq!(report.remapped_history, 1);
        assert_eq!(report.remapped_find_entries, 1);

        let new_work_canon = fs::canonicalize(&new_work).unwrap().to_string_lossy().to_string();
        assert!(tracker.folders.contains_key(&new_work_canon));
        assert!(tracker.folders[&new_work_canon].pinned);
        assert_eq!(tracker.folders[&new_work_canon].chapters["Ch 01.cbz"].page, 14);
        assert_eq!(cfg.manga_root_folders, vec![fs::canonicalize(&new_root).unwrap()]);
        assert_eq!(cfg.get_bookmark(&fs::canonicalize(&new_ch1).unwrap()), Some(14));

        let prog_after: Value =
            serde_json::from_str(&fs::read_to_string(&find_prog).unwrap()).unwrap();
        assert!(prog_after.get("/tmp/other_anime/ep1.mkv").is_some());
        assert!(prog_after
            .get(fs::canonicalize(&new_ch1).unwrap().to_string_lossy().as_ref())
            .is_some());

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn migrate_root_fallback_matches_renamed_subfolder() {
        let tmp = std::env::temp_dir().join(format!("aether_migrate_fb_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        let old_root = tmp.join("Old");
        let new_root = tmp.join("New");
        let new_ch_dir = new_root.join("Renamed Series/Year 1");
        fs::create_dir_all(&new_ch_dir).unwrap();
        let new_ch = new_ch_dir.join("unique_volume_99.pdf");
        fs::write(&new_ch, b"pdf").unwrap();

        let mut cfg = AppConfig::default();
        let mut tracker = LibraryTracker::default();
        let old_ch = old_root.join("Old Series/Year 1/unique_volume_99.pdf");
        tracker.history.push(crate::tracking::ReadingHistoryEntry {
            folder_key: old_root.join("Old Series/Year 1").to_string_lossy().to_string(),
            folder_name: "Year 1".into(),
            chapter_key: "unique_volume_99.pdf".into(),
            chapter_title: "unique_volume_99".into(),
            chapter_path: old_ch.to_string_lossy().to_string(),
            page: 5,
            total_pages: 100,
            completed: false,
            read_at: 2000,
            thumb_file: None,
            device: None,
            ..Default::default()
        });

        let report = migrate_root_progress_core(
            &old_root,
            &new_root,
            &mut cfg,
            &mut tracker,
            None,
            None,
            None,
            None,
        )
        .unwrap();
        assert_eq!(report.remapped_history, 1);
        assert_eq!(
            tracker.history[0].chapter_path,
            fs::canonicalize(&new_ch).unwrap().to_string_lossy()
        );
        let _ = fs::remove_dir_all(&tmp);
    }
}
