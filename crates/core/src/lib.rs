pub mod config;
pub mod error;
pub mod natural_sort;
pub mod scheduler;
pub mod tracking;
pub mod types;

pub use config::{
    AppConfig, GpuBackendPreference, OcrLanguageMode, ReadingDirection, ThemeMode, UiThemePreset,
    ZoomMode,
};
pub use error::{AetherError, AetherResult};
pub use natural_sort::{extract_chapter_badge, natural_cmp, smart_chapter_cmp};
pub use scheduler::{SharedScheduler, TaskPriority, TaskScheduler};
pub use tracking::{ChapterProgress, LibraryTracker, TrackedFolder};
pub use types::*;
