pub mod config;
pub mod error;
pub mod find_sync;
pub mod natural_sort;
pub mod scheduler;
pub mod tracking;
pub mod types;

pub use config::{
    AppConfig, GpuBackendPreference, HomeBgFitMode, OcrLanguageMode, ReadingDirection,
    ServerAutoStart, ThemeMode, UiFontStyle, UiThemePreset, ZoomMode,
};
pub use error::{AetherError, AetherResult};
pub use find_sync::{
    add_manga_root_to_find_config, find_config_dir, find_config_file, find_progress_file,
    is_under_manga_root, load_find_favorites_and_hidden, load_find_manga_config,
    merge_find_progress_into_tracker, remove_manga_root_from_find_config, set_find_hidden,
    sync_chapter_progress_to_find, sync_folder_chapters_to_find, toggle_find_favorite,
    FindMangaConfig,
};
pub use natural_sort::{extract_chapter_badge, natural_cmp, smart_chapter_cmp};
pub use scheduler::{SharedScheduler, TaskPriority, TaskScheduler};
pub use tracking::{
    ChapterProgress, FinishedChapterSummary, LibraryTracker, ReadingHistoryEntry, ResumeSeriesItem,
    TrackedFolder,
};
pub use types::*;
