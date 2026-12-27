use crate::config::AppConfig;
use crate::error::{AetherError, AetherResult};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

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
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct TrackedFolder {
    pub folder_path: String,
    pub display_name: String,
    pub tracked: bool,
    pub last_chapter_key: Option<String>,
    pub last_chapter_title: Option<String>,
    pub last_page: usize,
    pub last_total_pages: usize,
    pub cached_total_chapters: usize,
    pub saved_zoom: Option<f32>,
    pub updated_at: u64,
    pub chapters: HashMap<String, ChapterProgress>,
}

/// Converts a Unix timestamp into a human-friendly relative date label (e.g. `Today`, `Yesterday`,
/// `3 days ago`, or `YYYY-MM-DD`).
pub fn format_relative_timestamp(unix_secs: u64, now_secs: u64) -> String {
    if unix_secs == 0 {
        return String::new();
    }
    let diff = now_secs.saturating_sub(unix_secs);
    if diff < 60 {
        "Just now".into()
    } else if diff < 3600 {
        format!("{}m ago", diff / 60)
    } else if diff < 86_400 && (now_secs / 86_400) == (unix_secs / 86_400) {
        "Today".into()
    } else if (now_secs / 86_400).saturating_sub(unix_secs / 86_400) == 1 {
        "Yesterday".into()
    } else if diff < 7 * 86_400 {
        format!("{} days ago", (now_secs / 86_400).saturating_sub(unix_secs / 86_400).max(1))
    } else {
        // Howard Hinnant civil-from-days algorithm
        let z = (unix_secs / 86_400) as i64 + 719_468;
        let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
        let doe = (z - era * 146_097) as u64;
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let y = yoe as i64 + era * 400;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let d = doy - (153 * mp + 2) / 5 + 1;
        let m = if mp < 10 { mp + 3 } else { mp - 9 };
        let y = if m <= 2 { y + 1 } else { y };
        format!("{:04}-{:02}-{:02}", y, m, d)
    }
}

pub fn current_unix_secs() -> u64 {
    now_unix_secs()
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct LibraryTracker {
    pub folders: HashMap<String, TrackedFolder>,
}

impl LibraryTracker {
    pub fn storage_path() -> PathBuf {
        AppConfig::project_dirs()
            .map(|d| d.data_local_dir().join("library_tracker.json"))
            .unwrap_or_else(|| PathBuf::from("aetherview_tracker.json"))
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
            if let Ok(tracker) = serde_json::from_str::<LibraryTracker>(&contents) {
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
        let folder_key = Self::canonical_folder_key(dir);
        let Some(folder) = self.folders.get_mut(&folder_key) else {
            return false;
        };
        if !folder.tracked {
            return false;
        }

        let ts = now_unix_secs();
        let ch_key = Self::chapter_key(entry_path);
        let clamped_page = if total_pages > 0 {
            page.min(total_pages - 1)
        } else {
            page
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

        folder.last_chapter_key = Some(ch_key);
        folder.last_chapter_title = entry_path
            .file_stem()
            .or_else(|| entry_path.file_name())
            .map(|s| s.to_string_lossy().to_string());
        folder.last_page = clamped_page;
        folder.last_total_pages = ch.total_pages;
        folder.updated_at = ts;

        !was_completed && ch.completed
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
        let ch = folder.chapters.entry(ch_key).or_default();
        ch.completed = !ch.completed;
        ch.updated_at = now_unix_secs();
        ch.completed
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
    fn relative_timestamp_formats_human_labels() {
        let day = 86_400;
        let base = 20_000 * day + 40_000;
        assert_eq!(format_relative_timestamp(base - 15, base), "Just now");
        assert_eq!(format_relative_timestamp(base - 300, base), "5m ago");
        assert_eq!(format_relative_timestamp(base - 7200, base), "Today");
        assert_eq!(format_relative_timestamp(base - day, base), "Yesterday");
        assert_eq!(format_relative_timestamp(base - 3 * day, base), "3 days ago");
        assert_eq!(format_relative_timestamp(0, 0), "");
        assert!(format_relative_timestamp(base - 30 * day, base).contains('-'));
    }
}
