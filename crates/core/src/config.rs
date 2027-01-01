use crate::error::{AetherError, AetherResult};
use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemeMode {
    Dark,
    Light,
    System,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum UiThemePreset {
    #[default]
    Midnight,
    Obsidian,
    Graphite,
    Nord,
    Light,
}

impl UiThemePreset {
    pub const ALL: [Self; 5] = [
        Self::Midnight,
        Self::Obsidian,
        Self::Graphite,
        Self::Nord,
        Self::Light,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Midnight => "Midnight",
            Self::Obsidian => "Obsidian",
            Self::Graphite => "Graphite",
            Self::Nord => "Nord",
            Self::Light => "Light",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ZoomMode {
    FitWindow,
    FitWidth,
    FitHeight,
    ActualSize,
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReadingDirection {
    LeftToRight,
    RightToLeft,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GpuBackendPreference {
    Vulkan,
    AutoHardware,
    FallbackSoftware,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OcrLanguageMode {
    ArabicAndEnglish,
    ArabicOnly,
    EnglishOnly,
    Auto,
}

impl std::fmt::Display for OcrLanguageMode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ArabicAndEnglish => write!(f, "Arabic + English (Bilingual)"),
            Self::ArabicOnly => write!(f, "Arabic Only (RTL)"),
            Self::EnglishOnly => write!(f, "English Only (LTR)"),
            Self::Auto => write!(f, "Auto-Detect Script"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum UiFontStyle {
    #[default]
    SfPro,
    SfItalic,
    Hybrid,
}

impl UiFontStyle {
    pub const ALL: [Self; 3] = [Self::SfPro, Self::SfItalic, Self::Hybrid];

    pub fn label(self) -> &'static str {
        match self {
            Self::SfPro => "SF Pro",
            Self::SfItalic => "SF Italic",
            Self::Hybrid => "Hybrid",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ServerAutoStart {
    #[default]
    Manual,
    WithApp,
    WithSystem,
}

impl ServerAutoStart {
    pub const ALL: [Self; 3] = [Self::Manual, Self::WithApp, Self::WithSystem];

    pub fn label(self) -> &'static str {
        match self {
            Self::Manual => "Manual",
            Self::WithApp => "With App",
            Self::WithSystem => "System Boot",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum DefaultGridFilter {
    #[default]
    All,
    Unread,
}

impl DefaultGridFilter {
    pub const ALL: [Self; 2] = [Self::All, Self::Unread];

    pub fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Unread => "Unread",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum HomeBgFitMode {
    #[default]
    AutoFit,
    Contain,
    Fill,
}

impl HomeBgFitMode {
    pub const ALL: [Self; 3] = [Self::AutoFit, Self::Contain, Self::Fill];

    pub fn label(self) -> &'static str {
        match self {
            Self::AutoFit => "Auto Fit",
            Self::Contain => "Contain",
            Self::Fill => "Fill",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub theme: ThemeMode,
    pub ui_theme: UiThemePreset,
    pub font_style: UiFontStyle,
    pub accent_rgb: [u8; 3],
    pub default_zoom_mode: ZoomMode,
    pub default_cbz_direction: ReadingDirection,
    pub two_page_spread: bool,
    pub show_sidebar: bool,
    pub show_info_panel: bool,
    pub thumbnail_size: u32,
    pub memory_cache_limit_mb: usize,
    pub disk_cache_limit_mb: usize,
    pub vram_limit_mb: usize,
    pub max_image_dimension: u32,
    pub gpu_backend: GpuBackendPreference,
    pub ocr_language: OcrLanguageMode,
    pub ocr_use_cuda: bool,
    pub ocr_models_dir: PathBuf,
    pub recent_files: Vec<PathBuf>,
    pub document_bookmarks: HashMap<String, usize>,
    pub document_zooms: HashMap<String, f32>,
    pub window_width: u32,
    pub window_height: u32,
    pub manga_root_folders: Vec<PathBuf>,
    pub novel_root_folders: Vec<PathBuf>,
    pub manga_work_folders: Vec<PathBuf>,
    pub novel_work_folders: Vec<PathBuf>,
    pub novel_auto_dark_mode: bool,
    pub home_bg_image_path: Option<PathBuf>,
    pub home_bg_blur: f32,
    pub home_bg_dim: f32,
    pub home_bg_fit: HomeBgFitMode,
    pub home_bg_crop: [f32; 4],
    pub sync_home_bg_to_web: bool,
    pub archived_folders: Vec<PathBuf>,
    pub default_grid_filter: DefaultGridFilter,
    pub blur_unread_folders: Vec<PathBuf>,
    pub manga_server_enabled: bool,
    pub manga_server_port: u16,
    pub manga_server_autostart: ServerAutoStart,
    pub endless_reading: bool,
}

impl Default for AppConfig {
    fn default() -> Self {
        let dirs = Self::project_dirs();
        let models_dir = dirs
            .as_ref()
            .map(|d| d.data_local_dir().join("models"))
            .unwrap_or_else(|| PathBuf::from("assets/models"));

        Self {
            theme: ThemeMode::Dark,
            ui_theme: UiThemePreset::Midnight,
            font_style: UiFontStyle::SfPro,
            accent_rgb: [10, 132, 255],
            default_zoom_mode: ZoomMode::FitWindow,
            default_cbz_direction: ReadingDirection::LeftToRight,
            two_page_spread: false,
            show_sidebar: false,
            show_info_panel: false,
            thumbnail_size: 160,
            memory_cache_limit_mb: 1024,
            disk_cache_limit_mb: 2048,
            vram_limit_mb: 2048,
            max_image_dimension: 32768,
            gpu_backend: GpuBackendPreference::Vulkan,
            ocr_language: OcrLanguageMode::ArabicAndEnglish,
            ocr_use_cuda: true,
            ocr_models_dir: models_dir,
            recent_files: Vec::new(),
            document_bookmarks: HashMap::new(),
            document_zooms: HashMap::new(),
            window_width: 1600,
            window_height: 960,
            manga_root_folders: Vec::new(),
            novel_root_folders: Vec::new(),
            manga_work_folders: Vec::new(),
            novel_work_folders: Vec::new(),
            novel_auto_dark_mode: false,
            home_bg_image_path: None,
            home_bg_blur: 10.0,
            home_bg_dim: 0.55,
            home_bg_fit: HomeBgFitMode::AutoFit,
            home_bg_crop: [0.0, 0.0, 1.0, 1.0],
            sync_home_bg_to_web: false,
            archived_folders: Vec::new(),
            default_grid_filter: DefaultGridFilter::All,
            blur_unread_folders: Vec::new(),
            manga_server_enabled: false,
            manga_server_port: 47821,
            manga_server_autostart: ServerAutoStart::Manual,
            endless_reading: false,
        }
    }
}

impl AppConfig {
    pub fn project_dirs() -> Option<ProjectDirs> {
        ProjectDirs::from("org", "aetherview", "AetherView")
    }

    pub fn config_file_path() -> PathBuf {
        Self::project_dirs()
            .map(|d| d.config_dir().join("config.toml"))
            .unwrap_or_else(|| PathBuf::from("aetherview_config.toml"))
    }

    pub fn cache_dir_path() -> PathBuf {
        Self::project_dirs()
            .map(|d| d.cache_dir().to_path_buf())
            .unwrap_or_else(|| PathBuf::from(".aetherview_cache"))
    }

    pub fn load() -> Self {
        let path = Self::config_file_path();
        if let Ok(contents) = fs::read_to_string(&path) {
            if let Ok(cfg) = toml::from_str::<AppConfig>(&contents) {
                return cfg;
            }
        }
        let default_cfg = Self::default();
        let _ = default_cfg.save();
        default_cfg
    }

    pub fn save(&self) -> AetherResult<()> {
        let path = Self::config_file_path();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|source| AetherError::Io {
                path: parent.to_path_buf(),
                source,
            })?;
        }
        let serialized = toml::to_string_pretty(self)
            .map_err(|e| AetherError::ConfigError(e.to_string()))?;
        let tmp = path.with_extension("toml.tmp");
        fs::write(&tmp, serialized).map_err(|source| AetherError::Io {
            path: tmp.clone(),
            source,
        })?;
        fs::rename(&tmp, &path).map_err(|source| AetherError::Io { path, source })?;
        Ok(())
    }

    pub fn record_recent_file(&mut self, path: &Path) {
        let canonical = path.to_path_buf();
        self.recent_files.retain(|p| p != &canonical);
        self.recent_files.insert(0, canonical);
        if self.recent_files.len() > 20 {
            self.recent_files.truncate(20);
        }
    }

    pub fn save_bookmark(&mut self, path: &Path, page_index: usize) {
        self.document_bookmarks
            .insert(path.to_string_lossy().to_string(), page_index);
    }

    pub fn get_bookmark(&self, path: &Path) -> Option<usize> {
        self.document_bookmarks
            .get(&path.to_string_lossy().to_string())
            .copied()
    }

    pub fn save_zoom(&mut self, path: &Path, zoom: f32) {
        self.document_zooms
            .insert(path.to_string_lossy().to_string(), zoom.clamp(0.35, 4.5));
    }

    pub fn get_zoom(&self, path: &Path) -> Option<f32> {
        self.document_zooms
            .get(&path.to_string_lossy().to_string())
            .copied()
            .map(|z| z.clamp(0.35, 4.5))
    }

    pub fn is_folder_blur_unread(&self, dir: &Path) -> bool {
        let canon_dir = fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf());
        self.blur_unread_folders.iter().any(|entry| {
            let canon_entry = fs::canonicalize(entry).unwrap_or_else(|_| entry.clone());
            canon_dir == canon_entry || canon_dir.starts_with(&canon_entry)
        })
    }

    pub fn toggle_folder_blur_unread(&mut self, dir: &Path) -> bool {
        let canon_dir = fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf());
        if self.is_folder_blur_unread(&canon_dir) {
            self.blur_unread_folders.retain(|entry| {
                let canon_entry = fs::canonicalize(entry).unwrap_or_else(|_| entry.clone());
                !(canon_dir == canon_entry || canon_dir.starts_with(&canon_entry))
            });
            false
        } else {
            self.blur_unread_folders.push(canon_dir);
            true
        }
    }
}
