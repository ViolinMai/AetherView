use crate::config::AppConfig;
use crate::error::{AetherError, AetherResult};
use crate::natural_sort::{extract_chapter_badge, extract_volume_and_chapter_numbers};
use chrono::{DateTime, Datelike, Local, Timelike};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub fn format_unix_iso(unix_secs: u64) -> String {
    if unix_secs == 0 {
        return String::new();
    }
    DateTime::from_timestamp(unix_secs as i64, 0)
        .map(|dt| dt.with_timezone(&Local).to_rfc3339())
        .unwrap_or_default()
}

fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct ChapterProgress {
    pub page: usize,
    pub total_pages: usize,
    pub completed: bool,
    pub updated_at: u64,
    pub device: Option<String>,
    pub is_peek: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct TrackedFolder {
    pub folder_path: String,
    pub display_name: String,
    pub tracked: bool,
    pub pinned: bool,
    pub last_chapter_key: Option<String>,
    pub last_chapter_title: Option<String>,
    pub last_page: usize,
    pub last_total_pages: usize,
    pub cached_total_chapters: usize,
    pub saved_zoom: Option<f32>,
    pub updated_at: u64,
    pub last_device: Option<String>,
    pub last_session_id: Option<String>,
    pub chapters: HashMap<String, ChapterProgress>,
}

#[derive(Debug, Clone, Default)]
pub struct SmartProgressOutcome {
    pub newly_completed: bool,
    pub stale_rejected: bool,
    pub is_peek_ahead: bool,
    pub frontier_updated: bool,
    pub series_updated_at: u64,
}

#[derive(Debug, Clone)]
pub struct FinishedChapterSummary {
    pub folder_path: String,
    pub folder_name: String,
    pub chapter_key: String,
    pub chapter_title: String,
    pub chapter_path: PathBuf,
    pub updated_at: u64,
}

#[derive(Debug, Clone)]
pub struct ResumeSeriesItem {
    pub folder_path: String,
    pub folder_name: String,
    pub chapter_key: String,
    pub chapter_title: String,
    pub chapter_path: PathBuf,
    pub page: usize,
    pub total_pages: usize,
    pub percent: u8,
    pub updated_at: u64,
    pub device: Option<String>,
    pub completed_count: usize,
    pub total_chapters: usize,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ReadingHistoryEntry {
    pub folder_key: String,
    pub folder_name: String,
    pub chapter_key: String,
    pub chapter_title: String,
    pub chapter_path: String,
    pub page: usize,
    pub total_pages: usize,
    pub completed: bool,
    pub read_at: u64,
    pub thumb_file: Option<String>,
    pub device: Option<String>,
    // Detailed non-displayed metadata stored in JSON for richer search/archival.
    pub read_at_iso: Option<String>,
    pub read_date: Option<String>,
    pub read_time: Option<String>,
    pub read_weekday: Option<String>,
    pub read_year: Option<i32>,
    pub read_month: Option<u32>,
    pub read_day: Option<u32>,
    pub read_hour: Option<u32>,
    pub read_minute: Option<u32>,
    pub read_second: Option<u32>,
    pub chapter_badge: Option<String>,
    pub volume_number: Option<String>,
    pub chapter_number: Option<String>,
    pub first_read_at: Option<u64>,
    pub first_read_at_iso: Option<String>,
    pub read_count: u32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct HistoryExportEnvelope {
    pub version: u32,
    pub exported_at: u64,
    pub exported_at_iso: String,
    pub history: Vec<ReadingHistoryEntry>,
}

/// Fills rich local date/time, weekday, badge, volume, and chapter number fields inside a
/// history entry JSON record for future searching without altering display.
pub fn populate_history_metadata(entry: &mut ReadingHistoryEntry) {
    if entry.read_at > 0 {
        if let Some(dt_utc) = DateTime::from_timestamp(entry.read_at as i64, 0) {
            let dt = dt_utc.with_timezone(&Local);
            entry.read_at_iso = Some(dt.to_rfc3339());
            entry.read_date = Some(dt.format("%Y-%m-%d").to_string());
            entry.read_time = Some(dt.format("%H:%M:%S").to_string());
            entry.read_weekday = Some(dt.format("%A").to_string());
            entry.read_year = Some(dt.year());
            entry.read_month = Some(dt.month());
            entry.read_day = Some(dt.day());
            entry.read_hour = Some(dt.hour());
            entry.read_minute = Some(dt.minute());
            entry.read_second = Some(dt.second());
        }
    }
    if entry.first_read_at.is_none() && entry.read_at > 0 {
        entry.first_read_at = Some(entry.read_at);
    }
    if entry.first_read_at_iso.is_none() {
        if let Some(first_ts) = entry.first_read_at.filter(|&t| t > 0) {
            let iso = format_unix_iso(first_ts);
            if !iso.is_empty() {
                entry.first_read_at_iso = Some(iso);
            }
        }
    }
    if entry.read_count == 0 {
        entry.read_count = 1;
    }
    let title_src = if !entry.chapter_title.is_empty() {
        entry.chapter_title.as_str()
    } else {
        entry.chapter_key.as_str()
    };
    entry.chapter_badge = Some(extract_chapter_badge(title_src, 0));
    let (vol, ch) = extract_volume_and_chapter_numbers(title_src);
    entry.volume_number = vol;
    entry.chapter_number = ch;
}

/// Formats relative time followed by ` · <device>` when a device label is available.
pub fn format_relative_with_device(unix_secs: u64, now_secs: u64, device: Option<&str>) -> String {
    let base = format_relative_timestamp(unix_secs, now_secs);
    match device.map(str::trim).filter(|s| !s.is_empty()) {
        Some(d) if !base.is_empty() => format!("{base} · {d}"),
        Some(d) => d.to_string(),
        None => base,
    }
}

/// Converts a Unix timestamp into a human-friendly relative date label:
/// `Just now`, `Xm ago`, `1 hour ago`..`6 hours ago`, `Today`, `Yesterday`,
/// `X days ago`, `X week(s) ago`, `X month(s) ago`, `X year(s) ago`.
pub fn format_relative_timestamp(unix_secs: u64, now_secs: u64) -> String {
    if unix_secs == 0 {
        return String::new();
    }
    let diff = now_secs.saturating_sub(unix_secs);
    if diff < 60 {
        "Just now".into()
    } else if diff < 3600 {
        format!("{}m ago", diff / 60)
    } else if diff < 7 * 3600 {
        let h = diff / 3600;
        if h == 1 {
            "1 hour ago".into()
        } else {
            format!("{} hours ago", h)
        }
    } else {
        let days = (now_secs / 86_400).saturating_sub(unix_secs / 86_400);
        if diff < 86_400 && days == 0 {
            "Today".into()
        } else if days <= 1 {
            "Yesterday".into()
        } else if days < 7 {
            format!("{} days ago", days)
        } else if days < 30 {
            let w = days / 7;
            if w == 1 {
                "1 week ago".into()
            } else {
                format!("{} weeks ago", w)
            }
        } else if days < 365 {
            let mo = days / 30;
            if mo == 1 {
                "1 month ago".into()
            } else {
                format!("{} months ago", mo)
            }
        } else {
            let y = days / 365;
            if y == 1 {
                "1 year ago".into()
            } else {
                format!("{} years ago", y)
            }
        }
    }
}

pub fn current_unix_secs() -> u64 {
    now_unix_secs()
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct LibraryTracker {
    pub folders: HashMap<String, TrackedFolder>,
    pub history: Vec<ReadingHistoryEntry>,
}

impl LibraryTracker {
    pub fn storage_path() -> PathBuf {
        AppConfig::project_dirs()
            .map(|d| d.data_local_dir().join("library_tracker.json"))
            .unwrap_or_else(|| PathBuf::from("aetherview_tracker.json"))
    }

    pub fn history_thumbs_dir() -> PathBuf {
        AppConfig::project_dirs()
            .map(|d| d.data_local_dir().join("history_thumbs"))
            .unwrap_or_else(|| PathBuf::from("aetherview_history_thumbs"))
    }

    #[allow(clippy::too_many_arguments)]
    pub fn upsert_history_entry(
        &mut self,
        dir: &Path,
        entry_path: &Path,
        page: usize,
        total_pages: usize,
        completed: bool,
        read_at: u64,
        thumb_file: Option<String>,
    ) {
        self.upsert_history_entry_with_device(
            dir,
            entry_path,
            page,
            total_pages,
            completed,
            read_at,
            thumb_file,
            None,
        );
    }

    #[allow(clippy::too_many_arguments)]
    pub fn upsert_history_entry_with_device(
        &mut self,
        dir: &Path,
        entry_path: &Path,
        page: usize,
        total_pages: usize,
        completed: bool,
        read_at: u64,
        thumb_file: Option<String>,
        device: Option<&str>,
    ) {
        let folder_key = Self::canonical_folder_key(dir);
        let folder_name = dir
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| folder_key.clone());
        let chapter_key = Self::chapter_key(entry_path);
        let chapter_title = entry_path
            .file_stem()
            .or_else(|| entry_path.file_name())
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| chapter_key.clone());
        let chapter_path = entry_path.to_string_lossy().to_string();
        let dev_owned = device.map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);

        if let Some(existing) = self
            .history
            .iter_mut()
            .find(|h| h.folder_key == folder_key && h.chapter_key == chapter_key)
        {
            if existing.thumb_file.is_none() && thumb_file.is_some() {
                existing.thumb_file = thumb_file;
            }
            // Preserve existing completed history entries untouched during re-reads unless
            // the user explicitly marked the chapter unread first.
            if existing.completed {
                if existing.read_at_iso.is_none()
                    || existing.chapter_badge.is_none()
                    || (existing.volume_number.is_none() && existing.chapter_number.is_none())
                {
                    populate_history_metadata(existing);
                }
                return;
            }
            existing.folder_name = folder_name;
            existing.chapter_title = chapter_title;
            existing.chapter_path = chapter_path;
            existing.page = page;
            if total_pages > 0 {
                existing.total_pages = total_pages;
            }
            existing.completed = completed;
            if read_at >= existing.read_at {
                existing.read_at = read_at;
            }
            if dev_owned.is_some() {
                existing.device = dev_owned;
            }
            existing.read_count = existing.read_count.saturating_add(1);
            populate_history_metadata(existing);
        } else {
            let mut entry = ReadingHistoryEntry {
                folder_key,
                folder_name,
                chapter_key,
                chapter_title,
                chapter_path,
                page,
                total_pages,
                completed,
                read_at,
                thumb_file,
                device: dev_owned,
                first_read_at: (read_at > 0).then_some(read_at),
                read_count: 1,
                ..Default::default()
            };
            populate_history_metadata(&mut entry);
            self.history.push(entry);
        }

        self.history.sort_by(|a, b| b.read_at.cmp(&a.read_at));
    }

    /// Removes explicitly selected `(folder_key, chapter_key)` entries from history.
    pub fn remove_history_entries(&mut self, keys: &[(String, String)]) -> usize {
        let before = self.history.len();
        self.history.retain(|h| {
            !keys
                .iter()
                .any(|(fk, ck)| fk == &h.folder_key && ck == &h.chapter_key)
        });
        before.saturating_sub(self.history.len())
    }

    /// Exports the full history with rich date/time and volume/chapter metadata to JSON.
    pub fn export_history_json(&self) -> AetherResult<String> {
        let now = now_unix_secs();
        let mut hist = self.history_sorted();
        for entry in &mut hist {
            populate_history_metadata(entry);
        }
        let env = HistoryExportEnvelope {
            version: 1,
            exported_at: now,
            exported_at_iso: format_unix_iso(now),
            history: hist,
        };
        serde_json::to_string_pretty(&env).map_err(|e| AetherError::ConfigError(e.to_string()))
    }

    /// Non-destructively imports history entries from an export envelope, full tracker JSON,
    /// or raw array of `ReadingHistoryEntry`. Returns `(total_parsed, added_or_updated)`.
    pub fn import_history_json(&mut self, raw: &str) -> AetherResult<(usize, usize)> {
        let incoming: Vec<ReadingHistoryEntry> =
            if let Ok(env) = serde_json::from_str::<HistoryExportEnvelope>(raw) {
                env.history
            } else if let Ok(tracker) = serde_json::from_str::<LibraryTracker>(raw) {
                tracker.history
            } else if let Ok(vec) = serde_json::from_str::<Vec<ReadingHistoryEntry>>(raw) {
                vec
            } else {
                return Err(AetherError::ConfigError(
                    "Invalid history JSON format".to_string(),
                ));
            };

        let parsed = incoming.len();
        let mut changed = 0usize;

        for mut item in incoming {
            if item.folder_key.is_empty() && item.chapter_key.is_empty() {
                continue;
            }
            populate_history_metadata(&mut item);
            if let Some(existing) = self
                .history
                .iter_mut()
                .find(|h| h.folder_key == item.folder_key && h.chapter_key == item.chapter_key)
            {
                let mut touched = false;
                if existing.thumb_file.is_none() && item.thumb_file.is_some() {
                    existing.thumb_file = item.thumb_file;
                    touched = true;
                }
                if existing.device.is_none() && item.device.is_some() {
                    existing.device = item.device;
                    touched = true;
                }
                if let (Some(ef), Some(itf)) = (existing.first_read_at, item.first_read_at) {
                    if itf > 0 && itf < ef {
                        existing.first_read_at = Some(itf);
                        existing.first_read_at_iso = Some(format_unix_iso(itf));
                        touched = true;
                    }
                } else if existing.first_read_at.is_none() && item.first_read_at.is_some() {
                    existing.first_read_at = item.first_read_at;
                    existing.first_read_at_iso = item.first_read_at_iso;
                    touched = true;
                }
                if !existing.completed && (item.completed || item.read_at > existing.read_at) {
                    existing.completed = existing.completed || item.completed;
                    existing.page = item.page;
                    if item.total_pages > 0 {
                        existing.total_pages = item.total_pages;
                    }
                    if item.read_at > existing.read_at {
                        existing.read_at = item.read_at;
                    }
                    populate_history_metadata(existing);
                    touched = true;
                }
                if existing.read_at_iso.is_none() {
                    populate_history_metadata(existing);
                    touched = true;
                }
                if touched {
                    changed += 1;
                }
            } else {
                self.history.push(item);
                changed += 1;
            }
        }

        self.history.sort_by(|a, b| b.read_at.cmp(&a.read_at));
        Ok((parsed, changed))
    }

    pub fn set_history_thumb(&mut self, folder_key: &str, chapter_key: &str, thumb_file: String) -> bool {
        if let Some(entry) = self
            .history
            .iter_mut()
            .find(|h| h.folder_key == folder_key && h.chapter_key == chapter_key)
        {
            if entry.thumb_file.as_deref() != Some(thumb_file.as_str()) {
                entry.thumb_file = Some(thumb_file);
                return true;
            }
        }
        false
    }

    pub fn backfill_history_from_roots(&mut self, roots: &[PathBuf]) -> bool {
        self.backfill_history_from_scope(roots, &[])
    }

    pub fn backfill_history_from_scope(&mut self, roots: &[PathBuf], works: &[PathBuf]) -> bool {
        let mut to_add: Vec<(PathBuf, PathBuf, usize, usize, bool, u64)> = Vec::new();
        for folder in self.folders.values() {
            if !folder.tracked {
                continue;
            }
            let dir = Path::new(&folder.folder_path);
            if (!roots.is_empty() || !works.is_empty())
                && !crate::find_sync::is_under_root_or_work(dir, roots, works)
            {
                continue;
            }
            for (ch_key, ch) in &folder.chapters {
                if !ch.completed && ch.page == 0 && ch.total_pages == 0 {
                    continue;
                }
                let already = self
                    .history
                    .iter()
                    .any(|h| h.folder_key == folder.folder_path && h.chapter_key == *ch_key);
                if !already {
                    to_add.push((
                        dir.to_path_buf(),
                        dir.join(ch_key),
                        ch.page,
                        ch.total_pages,
                        ch.completed,
                        ch.updated_at.max(folder.updated_at),
                    ));
                }
            }
        }
        let changed = !to_add.is_empty();
        for (dir, ch_path, page, total, completed, ts) in to_add {
            self.upsert_history_entry(&dir, &ch_path, page, total, completed, ts, None);
        }
        changed
    }

    pub fn history_sorted(&self) -> Vec<ReadingHistoryEntry> {
        let mut out = self.history.clone();
        out.sort_by(|a, b| b.read_at.cmp(&a.read_at));
        out
    }

    pub fn canonical_folder_key(dir: &Path) -> String {
        fs::canonicalize(dir)
            .unwrap_or_else(|_| dir.to_path_buf())
            .to_string_lossy()
            .to_string()
    }

    /// Keyed strictly by filename (never index) so adding/reordering chapters never breaks
    /// saved reading state or resume targets.
    pub fn chapter_key(path: &Path) -> String {
        path.file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| path.to_string_lossy().to_string())
    }

    pub fn load() -> Self {
        Self::load_from(&Self::storage_path())
    }

    pub fn load_from(path: &Path) -> Self {
        if let Ok(contents) = fs::read_to_string(path) {
            if let Ok(mut tracker) = serde_json::from_str::<LibraryTracker>(&contents) {
                for entry in &mut tracker.history {
                    if entry.read_at_iso.is_none()
                        || entry.chapter_badge.is_none()
                        || (entry.volume_number.is_none() && entry.chapter_number.is_none())
                    {
                        populate_history_metadata(entry);
                    }
                }
                return tracker;
            }
        }
        Self::default()
    }

    pub fn save(&self) -> AetherResult<()> {
        self.save_to(&Self::storage_path())
    }

    pub fn save_to(&self, path: &Path) -> AetherResult<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|source| AetherError::Io {
                path: parent.to_path_buf(),
                source,
            })?;
        }
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| AetherError::ConfigError(e.to_string()))?;
        let tmp = path.with_extension("json.tmp");
        fs::write(&tmp, &json).map_err(|source| AetherError::Io {
            path: tmp.clone(),
            source,
        })?;
        fs::rename(&tmp, path).map_err(|source| AetherError::Io {
            path: path.to_path_buf(),
            source,
        })?;
        Ok(())
    }

    pub fn is_folder_tracked(&self, dir: &Path) -> bool {
        let key = Self::canonical_folder_key(dir);
        self.folders.get(&key).map(|f| f.tracked).unwrap_or(false)
    }

    pub fn ensure_tracked_folder(&mut self, dir: &Path) -> &mut TrackedFolder {
        let key = Self::canonical_folder_key(dir);
        let display_name = dir
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| key.clone());
        let entry = self
            .folders
            .entry(key.clone())
            .or_insert_with(|| TrackedFolder {
                folder_path: key,
                display_name: display_name.clone(),
                tracked: true,
                ..Default::default()
            });
        entry.display_name = display_name;
        entry.tracked = true;
        entry
    }

    pub fn is_folder_pinned(&self, dir: &Path) -> bool {
        let key = Self::canonical_folder_key(dir);
        self.folders.get(&key).map(|f| f.pinned).unwrap_or(false)
    }

    pub fn toggle_pin_folder(&mut self, dir: &Path) -> bool {
        let key = Self::canonical_folder_key(dir);
        let display_name = dir
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| key.clone());
        let entry = self
            .folders
            .entry(key.clone())
            .or_insert_with(|| TrackedFolder {
                folder_path: key,
                display_name: display_name.clone(),
                tracked: true,
                pinned: false,
                ..Default::default()
            });
        entry.display_name = display_name;
        entry.pinned = !entry.pinned;
        if entry.pinned {
            entry.tracked = true;
        }
        entry.updated_at = now_unix_secs();
        entry.pinned
    }

    pub fn pinned_folders_sorted(&self) -> Vec<TrackedFolder> {
        let mut out: Vec<TrackedFolder> = self
            .folders
            .values()
            .filter(|f| f.pinned && Path::new(&f.folder_path).is_dir())
            .cloned()
            .collect();
        out.sort_by(|a, b| {
            b.updated_at
                .cmp(&a.updated_at)
                .then_with(|| a.display_name.cmp(&b.display_name))
        });
        out
    }

    pub fn last_finished_chapters(&self, limit: usize) -> Vec<FinishedChapterSummary> {
        self.last_finished_chapters_in_roots(&[], limit)
    }

    pub fn last_finished_chapters_in_roots(
        &self,
        roots: &[PathBuf],
        limit: usize,
    ) -> Vec<FinishedChapterSummary> {
        if limit == 0 {
            return Vec::new();
        }
        let mut items = Vec::new();
        for folder in self.folders.values() {
            if !folder.tracked {
                continue;
            }
            let dir = Path::new(&folder.folder_path);
            if !dir.is_dir() {
                continue;
            }
            if !roots.is_empty() && !crate::find_sync::is_under_manga_root(dir, roots) {
                continue;
            }
            for (ch_key, ch) in &folder.chapters {
                if !ch.completed {
                    continue;
                }
                let chapter_path = dir.join(ch_key);
                if !chapter_path.is_file() {
                    continue;
                }
                let chapter_title = Path::new(ch_key)
                    .file_stem()
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or_else(|| ch_key.clone());
                items.push(FinishedChapterSummary {
                    folder_path: folder.folder_path.clone(),
                    folder_name: folder.display_name.clone(),
                    chapter_key: ch_key.clone(),
                    chapter_title,
                    chapter_path,
                    updated_at: ch.updated_at,
                });
            }
        }
        items.sort_by(|a, b| {
            b.updated_at
                .cmp(&a.updated_at)
                .then_with(|| b.chapter_key.cmp(&a.chapter_key))
        });
        items.truncate(limit);
        items
    }

    /// Returns one resume entry per manga that currently has an in-progress chapter.
    pub fn in_progress_resume_items(&self) -> Vec<ResumeSeriesItem> {
        self.in_progress_resume_items_in_roots(&[])
    }

    pub fn in_progress_resume_items_in_roots(&self, roots: &[PathBuf]) -> Vec<ResumeSeriesItem> {
        self.in_progress_resume_items_in_scope(roots, &[])
    }

    pub fn in_progress_resume_items_in_scope(
        &self,
        roots: &[PathBuf],
        works: &[PathBuf],
    ) -> Vec<ResumeSeriesItem> {
        let mut out = Vec::new();
        for folder in self.folders.values() {
            if !folder.tracked {
                continue;
            }
            let dir = Path::new(&folder.folder_path);
            if !dir.is_dir() {
                continue;
            }
            if (!roots.is_empty() || !works.is_empty())
                && !crate::find_sync::is_under_root_or_work(dir, roots, works)
            {
                continue;
            }
            let completed_count = folder.chapters.values().filter(|c| c.completed).count();
            let total_chapters = folder.cached_total_chapters.max(folder.chapters.len());

            // Prefer folder's last_chapter_key if it exists and is not completed
            let mut chosen: Option<(String, usize, usize, u64)> = None;
            if let Some(last_key) = &folder.last_chapter_key {
                let p = dir.join(last_key);
                if p.exists() {
                    if let Some(ch) = folder.chapters.get(last_key) {
                        if !ch.completed {
                            chosen = Some((
                                last_key.clone(),
                                ch.page,
                                ch.total_pages,
                                ch.updated_at.max(folder.updated_at),
                            ));
                        }
                    } else if folder.last_page > 0 || folder.last_total_pages > 0 {
                        chosen = Some((
                            last_key.clone(),
                            folder.last_page,
                            folder.last_total_pages,
                            folder.updated_at,
                        ));
                    }
                }
            }

            // Fallback: most recently updated non-completed, non-peek chapter with progress
            if chosen.is_none() {
                let mut best: Option<(String, usize, usize, u64)> = None;
                for (ch_key, ch) in &folder.chapters {
                    if ch.completed || ch.is_peek || (ch.page == 0 && ch.total_pages == 0) {
                        continue;
                    }
                    let p = dir.join(ch_key);
                    if !p.exists() {
                        continue;
                    }
                    if best
                        .as_ref()
                        .map(|(_, _, _, ts)| ch.updated_at > *ts)
                        .unwrap_or(true)
                    {
                        best = Some((ch_key.clone(), ch.page, ch.total_pages, ch.updated_at));
                    }
                }
                chosen = best;
            }

            if let Some((ch_key, page, total_pages, updated_at)) = chosen {
                let chapter_path = dir.join(&ch_key);
                let chapter_title = Path::new(&ch_key)
                    .file_stem()
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or_else(|| ch_key.clone());
                let percent = if total_pages > 0 {
                    (((page + 1).min(total_pages) as f32 / total_pages as f32) * 100.0)
                        .round()
                        .clamp(1.0, 99.0) as u8
                } else {
                    0
                };
                let device = folder
                    .chapters
                    .get(&ch_key)
                    .and_then(|c| c.device.clone())
                    .or_else(|| folder.last_device.clone());
                out.push(ResumeSeriesItem {
                    folder_path: folder.folder_path.clone(),
                    folder_name: folder.display_name.clone(),
                    chapter_key: ch_key,
                    chapter_title,
                    chapter_path,
                    page,
                    total_pages,
                    percent,
                    updated_at,
                    device,
                    completed_count,
                    total_chapters,
                });
            }
        }
        out.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
        out
    }

    pub fn toggle_track_folder(&mut self, dir: &Path) -> bool {
        let key = Self::canonical_folder_key(dir);
        let display_name = dir
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| key.clone());
        let entry = self
            .folders
            .entry(key.clone())
            .or_insert_with(|| TrackedFolder {
                folder_path: key,
                display_name: display_name.clone(),
                tracked: false,
                ..Default::default()
            });
        entry.display_name = display_name;
        entry.tracked = !entry.tracked;
        entry.updated_at = now_unix_secs();
        entry.tracked
    }

    pub fn get_folder(&self, dir: &Path) -> Option<&TrackedFolder> {
        let key = Self::canonical_folder_key(dir);
        self.folders.get(&key)
    }

    pub fn chapter_progress(&self, dir: &Path, entry_path: &Path) -> Option<&ChapterProgress> {
        let folder = self.get_folder(dir)?;
        let ch_key = Self::chapter_key(entry_path);
        folder.chapters.get(&ch_key)
    }

    /// Records progress for a chapter ONLY if its folder is tracked.
    /// Returns `true` if this call newly marked the chapter completed.
    pub fn record_progress(
        &mut self,
        dir: &Path,
        entry_path: &Path,
        page: usize,
        total_pages: usize,
        force_completed: bool,
    ) -> bool {
        self.record_progress_with_device(
            dir,
            entry_path,
            page,
            total_pages,
            force_completed,
            Some("PC"),
        )
    }

    /// Returns the index of the current reading frontier inside `ordered_chapter_keys`.
    /// Prefers `last_chapter_key`, otherwise the highest completed non-peek chapter,
    /// otherwise the highest in-progress non-peek chapter.
    pub fn reading_frontier_index(
        &self,
        dir: &Path,
        ordered_chapter_keys: &[String],
    ) -> Option<usize> {
        let folder = self.get_folder(dir)?;
        if let Some(last_key) = folder.last_chapter_key.as_deref() {
            if let Some(idx) = ordered_chapter_keys.iter().position(|k| k == last_key) {
                return Some(idx);
            }
        }
        if let Some(idx) = ordered_chapter_keys.iter().rposition(|k| {
            folder
                .chapters
                .get(k)
                .map(|c| c.completed && !c.is_peek)
                .unwrap_or(false)
        }) {
            return Some(idx);
        }
        ordered_chapter_keys.iter().rposition(|k| {
            folder
                .chapters
                .get(k)
                .map(|c| !c.is_peek && (c.page > 0 || c.total_pages > 0))
                .unwrap_or(false)
        })
    }

    /// Returns `true` when `chapter_key` jumps > 3 chapters ahead of the current reading
    /// frontier over at least 3 unread intermediate chapters.
    pub fn is_far_ahead_peek(
        &self,
        dir: &Path,
        chapter_key: &str,
        ordered_chapter_keys: &[String],
    ) -> bool {
        let Some(folder) = self.get_folder(dir) else {
            return false;
        };
        let Some(anchor_idx) = self.reading_frontier_index(dir, ordered_chapter_keys) else {
            return false;
        };
        let Some(target_idx) = ordered_chapter_keys.iter().position(|k| k == chapter_key) else {
            return false;
        };
        if target_idx <= anchor_idx + 3 {
            return false;
        }
        let unread_between = ordered_chapter_keys[(anchor_idx + 1)..target_idx]
            .iter()
            .filter(|k| !folder.chapters.get(*k).map(|c| c.completed).unwrap_or(false))
            .count();
        unread_between >= 3
    }

    pub fn record_progress_with_device(
        &mut self,
        dir: &Path,
        entry_path: &Path,
        page: usize,
        total_pages: usize,
        force_completed: bool,
        device: Option<&str>,
    ) -> bool {
        self.record_progress_smart(
            dir,
            entry_path,
            page,
            total_pages,
            force_completed,
            device,
            &[],
            None,
            None,
            false,
        )
        .newly_completed
    }

    #[allow(clippy::too_many_arguments)]
    pub fn record_progress_smart(
        &mut self,
        dir: &Path,
        entry_path: &Path,
        page: usize,
        total_pages: usize,
        force_completed: bool,
        device: Option<&str>,
        ordered_chapter_keys: &[String],
        client_session_at: Option<u64>,
        client_session_id: Option<&str>,
        force_set_current: bool,
    ) -> SmartProgressOutcome {
        let folder_key = Self::canonical_folder_key(dir);
        let Some(folder) = self.folders.get_mut(&folder_key) else {
            return SmartProgressOutcome::default();
        };
        if !folder.tracked {
            return SmartProgressOutcome::default();
        }

        let ts = now_unix_secs();
        let ch_key = Self::chapter_key(entry_path);
        let clamped_page = if total_pages > 0 {
            page.min(total_pages - 1)
        } else {
            page
        };
        let dev_owned = device
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        let sess_owned = client_session_id
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);

        let anchor_idx = folder
            .last_chapter_key
            .as_deref()
            .and_then(|lk| ordered_chapter_keys.iter().position(|k| k == lk))
            .or_else(|| {
                ordered_chapter_keys.iter().rposition(|k| {
                    folder
                        .chapters
                        .get(k)
                        .map(|c| c.completed && !c.is_peek)
                        .unwrap_or(false)
                })
            })
            .or_else(|| {
                ordered_chapter_keys.iter().rposition(|k| {
                    folder
                        .chapters
                        .get(k)
                        .map(|c| !c.is_peek && (c.page > 0 || c.total_pages > 0))
                        .unwrap_or(false)
                })
            });
        let target_idx = ordered_chapter_keys.iter().position(|k| k == &ch_key);

        // Stale cross-device guard: prevent a sleeping/stale tab from overwriting newer progress.
        let different_session = sess_owned.is_some()
            && folder.last_session_id.is_some()
            && folder.last_session_id.as_deref() != sess_owned.as_deref();
        let different_device = dev_owned.is_some()
            && folder.last_device.is_some()
            && folder.last_device.as_deref() != dev_owned.as_deref();
        let server_is_newer = client_session_at
            .map(|sat| sat > 0 && folder.updated_at > sat)
            .unwrap_or(false);
        let same_as_last = folder.last_chapter_key.as_deref() == Some(ch_key.as_str());

        if !force_set_current
            && server_is_newer
            && (different_session || different_device || !same_as_last)
        {
            let advances_same_chapter = same_as_last && clamped_page > folder.last_page;
            let advances_sequentially = match (anchor_idx, target_idx) {
                (Some(a), Some(t)) => t > a && t <= a + 3,
                _ => false,
            };
            if !advances_same_chapter && !advances_sequentially {
                return SmartProgressOutcome {
                    stale_rejected: true,
                    series_updated_at: folder.updated_at,
                    ..Default::default()
                };
            }
        }

        let peek_ahead = !force_set_current
            && match (anchor_idx, target_idx) {
                (Some(a), Some(t)) if t > a + 3 => {
                    let unread_between = ordered_chapter_keys[(a + 1)..t]
                        .iter()
                        .filter(|k| {
                            !folder
                                .chapters
                                .get(*k)
                                .map(|c| c.completed)
                                .unwrap_or(false)
                        })
                        .count();
                    unread_between >= 3
                }
                _ => false,
            };
        let reading_earlier = !force_set_current
            && match (anchor_idx, target_idx) {
                (Some(a), Some(t)) => t < a,
                _ => false,
            };

        let ch = folder.chapters.entry(ch_key.clone()).or_default();
        let was_completed = ch.completed;
        let hit_end = total_pages > 0 && clamped_page + 1 >= total_pages;
        ch.page = clamped_page;
        if total_pages > 0 {
            ch.total_pages = total_pages;
        }
        ch.completed = was_completed || force_completed || hit_end;
        ch.updated_at = ts;
        if dev_owned.is_some() {
            ch.device = dev_owned.clone();
        }
        ch.is_peek = if force_set_current {
            false
        } else {
            peek_ahead
        };

        let completed_now = ch.completed;
        let total_now = ch.total_pages;

        let should_update_frontier =
            force_set_current || (!was_completed && !peek_ahead && !reading_earlier);
        let mut frontier_updated = false;
        if should_update_frontier {
            folder.last_chapter_key = Some(ch_key.clone());
            folder.last_chapter_title = entry_path
                .file_stem()
                .or_else(|| entry_path.file_name())
                .map(|s| s.to_string_lossy().to_string());
            folder.last_page = clamped_page;
            folder.last_total_pages = total_now;
            folder.updated_at = ts;
            if dev_owned.is_some() {
                folder.last_device = dev_owned.clone();
            }
            if sess_owned.is_some() {
                folder.last_session_id = sess_owned;
            }
            frontier_updated = true;
        }
        let series_updated_at = folder.updated_at;

        let has_completed_history = self
            .history
            .iter()
            .any(|h| h.folder_key == folder_key && h.chapter_key == ch_key && h.completed);
        if !was_completed || !has_completed_history {
            self.upsert_history_entry_with_device(
                dir,
                entry_path,
                clamped_page,
                total_now,
                completed_now,
                ts,
                None,
                dev_owned.as_deref(),
            );
        }

        SmartProgressOutcome {
            newly_completed: !was_completed && completed_now,
            stale_rejected: false,
            is_peek_ahead: peek_ahead,
            frontier_updated,
            series_updated_at,
        }
    }

    pub fn set_folder_zoom(&mut self, dir: &Path, zoom: f32) {
        let key = Self::canonical_folder_key(dir);
        if let Some(folder) = self.folders.get_mut(&key) {
            if folder.tracked {
                folder.saved_zoom = Some(zoom.clamp(0.35, 4.5));
            }
        }
    }

    pub fn get_folder_zoom(&self, dir: &Path) -> Option<f32> {
        let key = Self::canonical_folder_key(dir);
        self.folders
            .get(&key)
            .filter(|f| f.tracked)
            .and_then(|f| f.saved_zoom)
            .map(|z| z.clamp(0.35, 4.5))
    }

    pub fn set_folder_total_chapters(&mut self, dir: &Path, total: usize) {
        let key = Self::canonical_folder_key(dir);
        if let Some(folder) = self.folders.get_mut(&key) {
            if folder.tracked {
                folder.cached_total_chapters = total;
            }
        }
    }

    /// Returns all actively tracked folders whose path still exists on disk, sorted by most
    /// recently read first.
    pub fn tracked_folders_sorted(&self) -> Vec<TrackedFolder> {
        let mut out: Vec<TrackedFolder> = self
            .folders
            .values()
            .filter(|f| f.tracked && Path::new(&f.folder_path).is_dir())
            .cloned()
            .collect();
        out.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
        out
    }

    /// Toggles read/unread status manually for a chapter inside a tracked folder.
    /// Returns the new `completed` value (`false` if folder is not tracked).
    pub fn toggle_chapter_completed(&mut self, dir: &Path, entry_path: &Path) -> bool {
        let folder_key = Self::canonical_folder_key(dir);
        let Some(folder) = self.folders.get_mut(&folder_key) else {
            return false;
        };
        if !folder.tracked {
            return false;
        }
        let ch_key = Self::chapter_key(entry_path);
        let ts = now_unix_secs();
        let ch = folder.chapters.entry(ch_key).or_default();
        ch.completed = !ch.completed;
        ch.updated_at = ts;
        let new_completed = ch.completed;
        let pg = ch.page;
        let tot = ch.total_pages;
        if new_completed {
            self.upsert_history_entry(dir, entry_path, pg, tot, true, ts, None);
        }
        new_completed
    }

    /// Computes `(completed_count, total_count)` against the current on-disk entries so adding
    /// or deleting chapters never corrupts stats.
    pub fn stats_for_entries(&self, dir: &Path, entry_paths: &[PathBuf]) -> (usize, usize) {
        let total = entry_paths.len();
        let Some(folder) = self.get_folder(dir) else {
            return (0, total);
        };
        let completed = entry_paths
            .iter()
            .filter(|p| {
                let key = Self::chapter_key(p);
                folder
                    .chapters
                    .get(&key)
                    .map(|c| c.completed)
                    .unwrap_or(false)
            })
            .count();
        (completed, total)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tracking_persists_auto_completes_and_survives_new_chapters() {
        let tmp_dir = std::env::temp_dir().join(format!("aether_track_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp_dir);
        fs::create_dir_all(&tmp_dir).unwrap();
        let json_path = tmp_dir.join("tracker.json");

        let ch1 = tmp_dir.join("Ch 01.cbz");
        let ch2 = tmp_dir.join("Ch 02.cbz");
        let ch0 = tmp_dir.join("Ch 00.cbz");
        let ch3 = tmp_dir.join("Ch 03.cbz");

        let mut tracker = LibraryTracker::default();
        assert!(!tracker.is_folder_tracked(&tmp_dir));

        // Untracked folder ignores progress updates
        tracker.record_progress(&tmp_dir, &ch1, 5, 20, false);
        assert!(tracker.chapter_progress(&tmp_dir, &ch1).is_none());

        // Star / track folder
        assert!(tracker.toggle_track_folder(&tmp_dir));
        assert!(tracker.is_folder_tracked(&tmp_dir));

        // Auto-complete on last page
        assert!(tracker.record_progress(&tmp_dir, &ch1, 19, 20, false));
        // Partial progress on ch2
        assert!(!tracker.record_progress(&tmp_dir, &ch2, 7, 25, false));

        // Save and reload
        tracker.save_to(&json_path).unwrap();
        let mut reloaded = LibraryTracker::load_from(&json_path);
        assert!(reloaded.is_folder_tracked(&tmp_dir));

        // Adding new chapters before AND after existing chapters preserves read state & resume target!
        let expanded = vec![ch0.clone(), ch1.clone(), ch2.clone(), ch3.clone()];
        assert_eq!(reloaded.stats_for_entries(&tmp_dir, &expanded), (1, 4));
        let folder = reloaded.get_folder(&tmp_dir).unwrap();
        assert_eq!(folder.last_chapter_key.as_deref(), Some("Ch 02.cbz"));
        assert_eq!(folder.last_page, 7);
        assert!(reloaded.chapter_progress(&tmp_dir, &ch1).unwrap().completed);
        assert!(!reloaded.chapter_progress(&tmp_dir, &ch2).unwrap().completed);

        // Manual toggle read/unread
        assert!(reloaded.toggle_chapter_completed(&tmp_dir, &ch2));
        assert_eq!(reloaded.stats_for_entries(&tmp_dir, &expanded), (2, 4));
        assert!(!reloaded.toggle_chapter_completed(&tmp_dir, &ch2));
        assert_eq!(reloaded.stats_for_entries(&tmp_dir, &expanded), (1, 4));

        // Saved zoom persists across reloads
        reloaded.set_folder_zoom(&tmp_dir, 0.67);
        reloaded.set_folder_total_chapters(&tmp_dir, 4);
        reloaded.save_to(&json_path).unwrap();
        let reloaded2 = LibraryTracker::load_from(&json_path);
        assert!((reloaded2.get_folder_zoom(&tmp_dir).unwrap() - 0.67).abs() < 0.001);
        let list = reloaded2.tracked_folders_sorted();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].last_chapter_title.as_deref(), Some("Ch 02"));
        assert_eq!(list[0].cached_total_chapters, 4);

        let _ = fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn pin_finished_and_resume_queries() {
        let tmp_dir = std::env::temp_dir().join(format!("aether_pin_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp_dir);
        fs::create_dir_all(&tmp_dir).unwrap();
        let ch1 = tmp_dir.join("Ch 01.cbz");
        let ch2 = tmp_dir.join("Ch 02.cbz");
        let ch3 = tmp_dir.join("Ch 03.cbz");
        let ch4 = tmp_dir.join("Ch 04.cbz");
        let ch5 = tmp_dir.join("Ch 05.cbz");
        for p in [&ch1, &ch2, &ch3, &ch4, &ch5] {
            fs::write(p, b"cbz").unwrap();
        }

        let mut tracker = LibraryTracker::default();
        assert!(!tracker.is_folder_pinned(&tmp_dir));
        assert!(tracker.toggle_pin_folder(&tmp_dir));
        assert!(tracker.is_folder_pinned(&tmp_dir));
        assert!(tracker.is_folder_tracked(&tmp_dir));
        assert_eq!(tracker.pinned_folders_sorted().len(), 1);

        tracker.record_progress(&tmp_dir, &ch1, 19, 20, true);
        tracker.record_progress(&tmp_dir, &ch2, 19, 20, true);
        tracker.record_progress(&tmp_dir, &ch3, 19, 20, true);
        tracker.record_progress(&tmp_dir, &ch4, 19, 20, true);
        tracker.record_progress(&tmp_dir, &ch5, 8, 20, false);

        // Limit strictly caps finished chapters
        let fin3 = tracker.last_finished_chapters(3);
        assert_eq!(fin3.len(), 3);

        // One resume entry per manga
        let res = tracker.in_progress_resume_items();
        assert_eq!(res.len(), 1);
        assert_eq!(res[0].chapter_key, "Ch 05.cbz");
        assert_eq!(res[0].page, 8);
        assert_eq!(res[0].total_pages, 20);
        assert_eq!(res[0].percent, 45);

        assert!(!tracker.toggle_pin_folder(&tmp_dir));
        assert!(tracker.pinned_folders_sorted().is_empty());

        let _ = fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn relative_timestamp_formats_human_labels() {
        let day = 86_400;
        let base = 20_000 * day + 40_000;
        assert_eq!(format_relative_timestamp(base - 15, base), "Just now");
        assert_eq!(format_relative_timestamp(base - 300, base), "5m ago");
        assert_eq!(format_relative_timestamp(base - 3600, base), "1 hour ago");
        assert_eq!(format_relative_timestamp(base - 2 * 3600, base), "2 hours ago");
        assert_eq!(format_relative_timestamp(base - 6 * 3600, base), "6 hours ago");
        assert_eq!(format_relative_timestamp(base - 8 * 3600, base), "Today");
        assert_eq!(format_relative_timestamp(base - day, base), "Yesterday");
        assert_eq!(format_relative_timestamp(base - 3 * day, base), "3 days ago");
        assert_eq!(format_relative_timestamp(base - 8 * day, base), "1 week ago");
        assert_eq!(format_relative_timestamp(base - 16 * day, base), "2 weeks ago");
        assert_eq!(format_relative_timestamp(base - 35 * day, base), "1 month ago");
        assert_eq!(format_relative_timestamp(base - 95 * day, base), "3 months ago");
        assert_eq!(format_relative_timestamp(base - 400 * day, base), "1 year ago");
        assert_eq!(format_relative_timestamp(base - 800 * day, base), "2 years ago");
        assert_eq!(format_relative_timestamp(0, 0), "");
    }

    #[test]
    fn history_rich_metadata_reread_preservation_and_export_import() {
        let tmp_dir = std::env::temp_dir().join(format!("aether_hist_meta_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp_dir);
        fs::create_dir_all(&tmp_dir).unwrap();
        let ch1 = tmp_dir.join("Vol 3 Ch 12.5.cbz");
        let ch2 = tmp_dir.join("Ch 04.cbz");

        let mut tracker = LibraryTracker::default();
        tracker.ensure_tracked_folder(&tmp_dir);
        tracker.record_progress(&tmp_dir, &ch1, 19, 20, true);

        let orig = tracker.history[0].clone();
        assert!(orig.read_at_iso.is_some());
        assert!(orig.read_date.as_deref().unwrap_or("").len() == 10);
        assert!(orig.read_time.as_deref().unwrap_or("").len() == 8);
        assert!(orig.read_weekday.is_some());
        assert_eq!(orig.volume_number.as_deref(), Some("3"));
        assert_eq!(orig.chapter_number.as_deref(), Some("12.5"));
        assert_eq!(orig.first_read_at, Some(orig.read_at));
        assert!(orig.completed);

        // Re-reading an already-completed chapter must NOT overwrite its history timestamp/page
        tracker.upsert_history_entry_with_device(
            &tmp_dir,
            &ch1,
            2,
            20,
            false,
            orig.read_at + 9999,
            None,
            Some("iPad"),
        );
        let after = tracker.history[0].clone();
        assert_eq!(after.read_at, orig.read_at);
        assert_eq!(after.page, orig.page);
        assert!(after.completed);

        // Export & import into another tracker
        let json = tracker.export_history_json().unwrap();
        let mut other = LibraryTracker::default();
        other.upsert_history_entry(&tmp_dir, &ch2, 5, 10, false, orig.read_at + 10, None);
        let (parsed, changed) = other.import_history_json(&json).unwrap();
        assert_eq!(parsed, 1);
        assert_eq!(changed, 1);
        assert_eq!(other.history.len(), 2);

        // Explicit removal works
        let removed = other.remove_history_entries(&[(
            LibraryTracker::canonical_folder_key(&tmp_dir),
            LibraryTracker::chapter_key(&ch2),
        )]);
        assert_eq!(removed, 1);
        assert_eq!(other.history.len(), 1);

        let _ = fs::remove_dir_all(&tmp_dir);
    }

    fn make_ordered_series(prefix: &str, count: usize) -> (PathBuf, Vec<String>) {
        let dir = std::env::temp_dir().join(format!("{prefix}_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let mut keys = Vec::with_capacity(count);
        for i in 1..=count {
            let k = format!("Ch {i:02}.cbz");
            fs::write(dir.join(&k), b"cbz").unwrap();
            keys.push(k);
        }
        (dir, keys)
    }

    #[test]
    fn stale_device_wakeup_cannot_overwrite_newer_progress() {
        let (dir, keys) = make_ordered_series("aether_stale_ch", 35);
        let mut tracker = LibraryTracker::default();
        tracker.ensure_tracked_folder(&dir);

        // iPad opens Ch 20
        let r1 = tracker.record_progress_smart(
            &dir,
            &dir.join("Ch 20.cbz"),
            5,
            20,
            false,
            Some("iPad"),
            &keys,
            Some(0),
            Some("sess_ipad"),
            false,
        );
        assert!(!r1.stale_rejected);
        let ipad_session_at = r1.series_updated_at.saturating_sub(10);

        // iPhone advances to Ch 30 (newer timestamp)
        let r2 = tracker.record_progress_smart(
            &dir,
            &dir.join("Ch 30.cbz"),
            10,
            20,
            false,
            Some("iPhone"),
            &keys,
            Some(r1.series_updated_at),
            Some("sess_iphone"),
            true,
        );
        assert!(!r2.stale_rejected);
        assert_eq!(
            tracker.get_folder(&dir).unwrap().last_chapter_key.as_deref(),
            Some("Ch 30.cbz")
        );

        // Sleeping iPad wakes up and posts Ch 20 with stale session timestamp
        let r3 = tracker.record_progress_smart(
            &dir,
            &dir.join("Ch 20.cbz"),
            6,
            20,
            false,
            Some("iPad"),
            &keys,
            Some(ipad_session_at),
            Some("sess_ipad"),
            false,
        );
        assert!(r3.stale_rejected);
        let folder = tracker.get_folder(&dir).unwrap();
        assert_eq!(folder.last_chapter_key.as_deref(), Some("Ch 30.cbz"));
        assert_eq!(folder.last_page, 10);
        assert_eq!(folder.last_device.as_deref(), Some("iPhone"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn stale_device_same_chapter_cannot_regress_page() {
        let (dir, keys) = make_ordered_series("aether_stale_pg", 25);
        let mut tracker = LibraryTracker::default();
        tracker.ensure_tracked_folder(&dir);

        let r1 = tracker.record_progress_smart(
            &dir,
            &dir.join("Ch 20.cbz"),
            15,
            20,
            false,
            Some("iPhone"),
            &keys,
            Some(0),
            Some("sess_iphone"),
            false,
        );
        let stale_ts = r1.series_updated_at.saturating_sub(5);

        let r2 = tracker.record_progress_smart(
            &dir,
            &dir.join("Ch 20.cbz"),
            4,
            20,
            false,
            Some("iPad"),
            &keys,
            Some(stale_ts),
            Some("sess_ipad"),
            false,
        );
        assert!(r2.stale_rejected);
        assert_eq!(tracker.get_folder(&dir).unwrap().last_page, 15);
        assert_eq!(
            tracker.chapter_progress(&dir, &dir.join("Ch 20.cbz")).unwrap().page,
            15
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn peeking_far_ahead_does_not_corrupt_frontier() {
        let (dir, keys) = make_ordered_series("aether_peek", 75);
        let mut tracker = LibraryTracker::default();
        tracker.ensure_tracked_folder(&dir);

        // User reads up to Ch 30 P.8
        tracker.record_progress_smart(
            &dir,
            &dir.join("Ch 30.cbz"),
            8,
            20,
            false,
            Some("iPad"),
            &keys,
            None,
            Some("sess_1"),
            false,
        );
        assert!(tracker.is_far_ahead_peek(&dir, "Ch 70.cbz", &keys));
        assert!(!tracker.is_far_ahead_peek(&dir, "Ch 31.cbz", &keys));

        // Peek ahead at Ch 70 (and even hit the last page)
        let peek_res = tracker.record_progress_smart(
            &dir,
            &dir.join("Ch 70.cbz"),
            19,
            20,
            true,
            Some("iPhone"),
            &keys,
            None,
            Some("sess_2"),
            false,
        );
        assert!(peek_res.is_peek_ahead);
        assert!(!peek_res.frontier_updated);
        assert_eq!(
            tracker.get_folder(&dir).unwrap().last_chapter_key.as_deref(),
            Some("Ch 30.cbz")
        );
        assert!(tracker.chapter_progress(&dir, &dir.join("Ch 70.cbz")).unwrap().is_peek);

        // Resume item must still point to Ch 30!
        let res = tracker.in_progress_resume_items();
        assert_eq!(res.len(), 1);
        assert_eq!(res[0].chapter_key, "Ch 30.cbz");

        // Complete Ch 30 and peek Ch 72 in-progress — fallback must ignore peeked Ch 72
        tracker.record_progress_smart(
            &dir,
            &dir.join("Ch 30.cbz"),
            19,
            20,
            true,
            Some("iPad"),
            &keys,
            None,
            Some("sess_1"),
            false,
        );
        tracker.record_progress_smart(
            &dir,
            &dir.join("Ch 72.cbz"),
            5,
            20,
            false,
            Some("iPhone"),
            &keys,
            None,
            Some("sess_2"),
            false,
        );
        assert!(tracker.chapter_progress(&dir, &dir.join("Ch 72.cbz")).unwrap().is_peek);
        assert!(tracker.in_progress_resume_items().is_empty());

        // Explicitly moving frontier to Ch 70 clears is_peek and updates last_chapter_key
        let promoted = tracker.record_progress_smart(
            &dir,
            &dir.join("Ch 70.cbz"),
            2,
            20,
            false,
            Some("iPhone"),
            &keys,
            None,
            Some("sess_2"),
            true,
        );
        assert!(promoted.frontier_updated);
        assert_eq!(
            tracker.get_folder(&dir).unwrap().last_chapter_key.as_deref(),
            Some("Ch 70.cbz")
        );
        assert!(!tracker.chapter_progress(&dir, &dir.join("Ch 70.cbz")).unwrap().is_peek);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn new_series_starting_at_ch50_sets_frontier_normally() {
        let (dir, keys) = make_ordered_series("aether_start50", 60);
        let mut tracker = LibraryTracker::default();
        tracker.ensure_tracked_folder(&dir);
        assert!(!tracker.is_far_ahead_peek(&dir, "Ch 50.cbz", &keys));

        let res = tracker.record_progress_smart(
            &dir,
            &dir.join("Ch 50.cbz"),
            4,
            20,
            false,
            Some("iPad"),
            &keys,
            None,
            Some("sess_1"),
            false,
        );
        assert!(!res.is_peek_ahead);
        assert!(res.frontier_updated);
        assert_eq!(
            tracker.get_folder(&dir).unwrap().last_chapter_key.as_deref(),
            Some("Ch 50.cbz")
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn rereading_earlier_chapter_keeps_frontier() {
        let (dir, keys) = make_ordered_series("aether_reread", 35);
        let mut tracker = LibraryTracker::default();
        tracker.ensure_tracked_folder(&dir);

        tracker.record_progress_smart(
            &dir,
            &dir.join("Ch 30.cbz"),
            7,
            20,
            false,
            Some("PC"),
            &keys,
            None,
            Some("sess_pc"),
            false,
        );
        let res = tracker.record_progress_smart(
            &dir,
            &dir.join("Ch 12.cbz"),
            3,
            20,
            false,
            Some("PC"),
            &keys,
            None,
            Some("sess_pc"),
            false,
        );
        assert!(!res.is_peek_ahead);
        assert!(!res.frontier_updated);
        assert_eq!(
            tracker.get_folder(&dir).unwrap().last_chapter_key.as_deref(),
            Some("Ch 30.cbz")
        );

        let _ = fs::remove_dir_all(&dir);
    }
}
