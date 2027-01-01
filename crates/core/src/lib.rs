pub mod config;
pub mod error;
pub mod find_sync;
pub mod migration;
pub mod mummified;
pub mod natural_sort;
pub mod scheduler;
pub mod tracking;
pub mod types;

pub use config::{
    AppConfig, DefaultGridFilter, GpuBackendPreference, HomeBgFitMode, OcrLanguageMode,
    ReadingDirection, ServerAutoStart, ThemeMode, UiFontStyle, UiThemePreset, ZoomMode,
};
pub use error::{AetherError, AetherResult};
pub use find_sync::{
    add_library_root_to_find_config, add_manga_root_to_find_config, find_config_dir,
    find_config_file, find_progress_file, is_under_manga_root, is_under_root_or_work,
    load_find_favorites_and_hidden, load_find_manga_config, merge_find_progress_into_tracker,
    merge_find_progress_into_tracker_with_works, remove_library_root_from_find_config,
    remove_manga_root_from_find_config, set_find_hidden, sync_chapter_progress_to_find,
    sync_folder_chapters_to_find, toggle_find_favorite, FindMangaConfig,
};
pub use migration::{
    discover_migration_roots, migrate_root_progress, MigrationReport, MigrationRootInfo,
};
pub use mummified::{MummifiedChapter, MummifiedStore};
pub use natural_sort::{
    extract_chapter_badge, extract_volume_and_chapter_numbers, natural_cmp, smart_chapter_cmp,
};
pub use scheduler::{SharedScheduler, TaskPriority, TaskScheduler};
pub use tracking::{
    format_relative_with_device, format_unix_iso, populate_history_metadata, ChapterProgress,
    FinishedChapterSummary, HistoryExportEnvelope, LibraryTracker, ReadingHistoryEntry,
    ResumeSeriesItem, SmartProgressOutcome, TrackedFolder,
};
pub use types::*;
