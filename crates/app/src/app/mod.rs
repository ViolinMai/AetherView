pub mod dark_mode_jobs;
pub mod document;
pub mod editor;
pub mod library;
pub mod messages;
pub mod update;

use crate::theme::{
    font_set_for, resolve_iced_theme, rgb_to_hsv, FontSet, UiPalette, HEADER_HEIGHT,
    LEFT_SIDEBAR_WIDTH, RIGHT_PANEL_WIDTH,
};
use aether_archive::CbzDocument;
use aether_core::{
    AppConfig, AppMode, DecodedFrame, LibraryTracker, ReadingDirection, SharedScheduler,
    TaskScheduler, ZoomMode,
};
use aether_editing::{AspectRatioPreset, ExportFormatChoice, NonDestructivePipeline, ResampleFilter};
use aether_gpu::{CachedGpuSurface, GpuResourceManager, SharedGpuManager};
use aether_image::ImageEngine;
use aether_ocr::{OcrDocumentResult, OcrEngine};
use aether_pdf::{PdfDocumentHandle, PdfOutlineEntry, PdfSearchHit};
use aether_platform::{subscribe_wayland_dnd, PlatformDiagnostics};
use iced::futures::SinkExt;
use iced::widget::image::Handle as ImageHandle;
use iced::{Subscription, Task, Theme};
use lru::LruCache;
use messages::{
    ActiveContentType, ArchiveSubTab, ContextMenuState, DocumentLayoutMode, EditorTab,
    EndlessNextChapter, HomeCatalogFilter, HomeTab, LastReadingSession, LibraryEntry,
    LibraryFilterMode, LibrarySection, MangaWorkSummary, Message, NavLocation, NewChapterBatch,
    NextUpItem, SidebarTab,
};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::env;
use std::num::NonZeroUsize;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, AtomicUsize};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::Semaphore;
use tokio_util::sync::CancellationToken;

pub struct AetherApp {
    pub config: AppConfig,
    pub palette: UiPalette,
    pub font_set: FontSet,
    pub accent_hsv: (f32, f32, f32),
    pub show_settings_modal: bool,
    pub diagnostics: PlatformDiagnostics,
    pub show_diagnostics_modal: bool,
    pub content_type: ActiveContentType,
    pub mode: AppMode,
    pub is_fullscreen: bool,
    pub fullscreen_hud_visible: bool,
    pub is_dragging_files: bool,
    pub hovered_drop_files: Vec<PathBuf>,

    // Auto-Hide Chrome & Cursor Idle State (Top bar: hover-only; Bottom HUD: mouse-move + 1s idle)
    pub top_bar_anim: f32,
    pub top_bar_target: f32,
    pub bottom_hud_anim: f32,
    pub bottom_hud_target: f32,
    pub last_mouse_activity: Instant,
    pub last_cursor_pos: (f32, f32),
    pub cursor_hidden: bool,
    pub last_ui_tick: Option<Instant>,
    pub key_scroll_down_held: bool,
    pub key_scroll_up_held: bool,
    pub key_scroll_shift: bool,
    pub doc_wheel_target_y: Option<f64>,

    // Interactive Bottom-Left Smart Page Jump State
    pub page_jump_editing: bool,
    pub page_jump_input: String,
    pub page_jump_input_id: iced::widget::text_input::Id,

    // Persistent Manga/Folder Reading Tracker, Find Sync & Panels-Style Home Hub
    pub anonymous_mode: bool,
    pub tracker: LibraryTracker,
    pub last_tracker_save: Instant,
    pub last_zoom_save: Instant,
    pub last_reading_session: Option<LastReadingSession>,
    pub nav_back_stack: Vec<NavLocation>,
    pub nav_forward_stack: Vec<NavLocation>,
    pub is_replaying_nav: bool,
    pub find_manga_roots: Vec<PathBuf>,
    pub find_novel_roots: Vec<PathBuf>,
    pub find_custom_posters: HashMap<String, PathBuf>,
    pub find_favorites: HashSet<String>,
    pub find_hidden: HashSet<String>,
    pub dark_mode_job: Option<dark_mode_jobs::DarkModeJobProgress>,
    pub migration_status: Option<String>,
    pub home_tab: HomeTab,
    pub library_section: LibrarySection,
    pub home_selected_root: Option<PathBuf>,
    pub home_catalog_filter: HomeCatalogFilter,
    pub home_sidebar_collapsed: bool,
    pub home_pinned_expanded: bool,
    pub home_libraries_expanded: bool,
    pub home_search_query: String,
    pub history_search_query: String,
    pub history_page: usize,
    pub history_filter_work: Option<String>,
    pub history_filter_volume: Option<String>,
    pub history_filter_number: String,
    pub history_select_mode: bool,
    pub history_selected: HashSet<(String, String)>,
    pub history_io_status: Option<String>,
    pub archive_sub_tab: ArchiveSubTab,
    pub mummified_store: aether_core::MummifiedStore,
    pub mummified_covers: HashMap<String, (u32, u32, ImageHandle)>,
    pub mummified_inflight_covers: HashSet<String>,
    pub mummify_in_progress: bool,
    pub mummify_status: Option<String>,
    pub endless_next: Option<EndlessNextChapter>,
    pub endless_next_loading_idx: Option<usize>,
    pub home_catalog: Vec<MangaWorkSummary>,
    pub home_archived_catalog: Vec<MangaWorkSummary>,
    pub home_next_up: Vec<NextUpItem>,
    pub last_sync_mtimes: (u64, u64, u64),
    pub home_new_chapters: Vec<NewChapterBatch>,
    pub home_series_covers: HashMap<String, (u32, u32, ImageHandle)>,
    pub home_inflight_covers: HashSet<String>,
    pub home_chapter_covers: HashMap<PathBuf, (u32, u32, ImageHandle)>,
    pub home_inflight_chapter_covers: HashSet<PathBuf>,
    pub history_covers: HashMap<String, (u32, u32, ImageHandle)>,
    pub history_inflight_covers: HashSet<String>,
    pub doc_dark_mode: bool,
    pub home_bg_handle: Option<(u32, u32, ImageHandle)>,
    pub home_bg_gen: u64,
    pub view_slide_x: f32,
    pub view_slide_y: f32,
    pub view_slide_start: (f32, f32),
    pub view_slide_progress: f32,

    // Minimalist LAN Manga Server state
    pub manga_server_running: bool,
    pub manga_server_url: String,
    pub manga_server_error: Option<String>,
    pub manga_server_notice: Option<String>,
    pub manga_server_shutdown: Option<tokio::sync::watch::Sender<bool>>,

    // Core Subsystems
    pub scheduler: SharedScheduler,
    pub gpu_manager: SharedGpuManager,
    pub image_engine: Arc<ImageEngine>,
    pub ocr_engine: Arc<OcrEngine>,

    // Unified Folder Library (CBZ / PDF / Image Folders — GPU-Virtualized Grid)
    pub library_root: Option<PathBuf>,
    pub library_items: Vec<LibraryEntry>,
    pub current_library_index: Option<usize>,
    pub library_covers: LruCache<PathBuf, (u32, u32, ImageHandle)>,
    pub library_blurred_covers: LruCache<PathBuf, (u32, u32, ImageHandle)>,
    pub library_inflight_covers: HashSet<PathBuf>,
    pub library_inflight_blurred: HashSet<PathBuf>,
    pub library_failed_covers: HashSet<PathBuf>,
    pub library_select_mode: bool,
    pub library_selected: HashSet<usize>,
    pub library_selection_anchor: Option<usize>,
    pub context_menu: Option<ContextMenuState>,
    pub library_cover_semaphore: Arc<Semaphore>,
    pub library_filter: String,
    pub library_filter_mode: LibraryFilterMode,
    pub cached_filtered_library_indices: Vec<usize>,
    pub last_scheduled_lib_range: Option<(usize, usize)>,
    pub library_scroll_y: f64,
    pub library_wheel_target_y: Option<f64>,
    pub library_vp_size: (f32, f32),
    pub library_pending_autoscroll: Option<usize>,

    // Active Directory / File List & Virtualized Thumbnails
    pub directory_files: Vec<PathBuf>,
    pub current_index: usize,
    pub image_thumbs: HashMap<PathBuf, (u32, u32, ImageHandle)>,
    pub inflight_image_thumbs: HashSet<PathBuf>,

    // Active Image & GPU Surface
    pub base_frame: Option<DecodedFrame>,
    pub active_frame: Option<DecodedFrame>,
    pub active_surface: Option<CachedGpuSurface>,
    pub base_surface: Option<CachedGpuSurface>,
    pub status_message: String,
    pub error_banner: Option<String>,

    // Image Zoom & Strict In-Frame Pan State
    pub zoom_mode: ZoomMode,
    pub zoom_scale: f32,
    pub pan_x: f32,
    pub pan_y: f32,

    // Live Window & Document Viewport Size
    pub window_width: f32,
    pub window_height: f32,
    pub doc_vp_width: f32,
    pub doc_vp_height: f32,

    // Revamped 3-Tab Editor State
    pub editor_tab: EditorTab,
    pub crop_overlay_enabled: bool,
    pub compare_original: bool,
    pub edit_pipeline: NonDestructivePipeline,
    pub crop_aspect: AspectRatioPreset,
    pub interactive_crop_rect: Option<(u32, u32, u32, u32)>,
    pub resize_w_val: u32,
    pub resize_h_val: u32,
    pub resize_keep_aspect: bool,
    pub resize_filter: ResampleFilter,
    pub export_format: ExportFormatChoice,
    pub export_quality: u8,

    // GPU-Virtualized Document Engine State (PDF & CBZ — 300k+ pages)
    pub doc_id: u64,
    pub active_doc_id: Arc<AtomicU64>,
    pub active_doc_center: Arc<AtomicUsize>,
    pub doc_layout_mode: DocumentLayoutMode,
    pub doc_scroll_y: f64,
    pub doc_scroll_velocity: f64,
    pub doc_zoom: f32,
    pub doc_pan_x: f32,
    pub doc_rotation_deg: i32,
    pub doc_page_gap: f64,
    pub doc_is_scrubbing: bool,
    pub doc_last_zoom_instant: Option<Instant>,
    pub doc_last_tick_instant: Option<Instant>,
    pub doc_page_textures: HashMap<usize, (u32, CachedGpuSurface)>,
    pub doc_inflight_pages: HashSet<(usize, u32)>,
    pub doc_aspect_overrides: BTreeMap<usize, f32>,
    pub doc_render_semaphore: Arc<Semaphore>,
    pub doc_thumb_semaphore: Arc<Semaphore>,
    pub doc_thumbs: LruCache<usize, (u32, u32, ImageHandle)>,
    pub doc_thumb_view_map: HashMap<usize, ImageHandle>,
    pub doc_inflight_thumbs: HashSet<usize>,
    pub sidebar_tab: SidebarTab,
    pub sidebar_scroll_ratio: f64,

    // PDF Handle, Outline & Search
    pub pdf_doc: Option<PdfDocumentHandle>,
    pub pdf_page_index: usize,
    pub pdf_page_input: String,
    pub doc_outline: Vec<PdfOutlineEntry>,
    pub doc_search_query: String,
    pub doc_search_hits: Vec<PdfSearchHit>,
    pub doc_search_current: usize,
    pub doc_search_running: bool,
    pub search_cancel_token: Option<CancellationToken>,

    // CBZ Comic Reader
    pub cbz_doc: Option<CbzDocument>,
    pub cbz_page_index: usize,
    pub cbz_direction: ReadingDirection,

    // OCR & Live Text Spotlight State
    pub ocr_running: bool,
    pub ocr_result: Option<OcrDocumentResult>,
    pub selected_ocr_block: Option<usize>,
    pub selected_ocr_words: HashSet<(usize, usize)>,
}

impl AetherApp {
    pub fn boot() -> (Self, Task<Message>) {
        let mut config = AppConfig::load();
        config.show_sidebar = false;
        config.show_info_panel = false;

        let palette = UiPalette::from_config(config.ui_theme, config.accent_rgb);
        let font_set = font_set_for(config.font_style);
        let accent_hsv = rgb_to_hsv(config.accent_rgb[0], config.accent_rgb[1], config.accent_rgb[2]);

        let diagnostics = PlatformDiagnostics::detect(config.gpu_backend);
        let scheduler = Arc::new(TaskScheduler::new());
        let gpu_manager = Arc::new(GpuResourceManager::new(config.vram_limit_mb.min(512)));
        let cache = Arc::new(aether_image::ImageCacheSystem::new(
            config.memory_cache_limit_mb.min(384),
            AppConfig::cache_dir_path(),
        ));
        let image_engine = Arc::new(ImageEngine::new(cache, config.max_image_dimension));
        let ocr_engine = Arc::new(OcrEngine::new(
            config.ocr_models_dir.clone(),
            config.ocr_use_cuda,
        ));

        let thumb_cap = NonZeroUsize::new(64).expect("non-zero thumb cache");
        let cover_cap = NonZeroUsize::new(160).expect("non-zero cover cache");
        dark_mode_jobs::prune_expired_backups();
        let mut tracker = LibraryTracker::load();
        let find_cfg = aether_core::load_find_manga_config();
        let mut merged_roots = find_cfg.manga_roots.clone();
        for r in find_cfg
            .novel_roots
            .iter()
            .chain(config.manga_root_folders.iter())
            .chain(config.novel_root_folders.iter())
        {
            let canon = std::fs::canonicalize(r).unwrap_or_else(|_| r.clone());
            if canon.is_dir() && !merged_roots.contains(&canon) {
                merged_roots.push(canon);
            }
        }
        let mut merged_works = Vec::new();
        for w in config
            .manga_work_folders
            .iter()
            .chain(config.novel_work_folders.iter())
        {
            let canon = std::fs::canonicalize(w).unwrap_or_else(|_| w.clone());
            if canon.is_dir() && !merged_works.contains(&canon) {
                merged_works.push(canon);
            }
        }
        let mut tracker_dirty = aether_core::merge_find_progress_into_tracker_with_works(
            &mut tracker,
            &merged_roots,
            &merged_works,
        );
        if tracker.backfill_history_from_scope(&merged_roots, &merged_works) {
            tracker_dirty = true;
        }
        if tracker_dirty {
            let _ = tracker.save();
        }
        let anonymous_mode = env::args().any(|a| a == "--anonymous");

        let (find_favorites, find_hidden) = aether_core::load_find_favorites_and_hidden();

        let mut app = Self {
            palette,
            font_set,
            accent_hsv,
            show_settings_modal: false,
            zoom_mode: ZoomMode::FitWindow,
            cbz_direction: aether_core::ReadingDirection::LeftToRight,
            diagnostics,
            show_diagnostics_modal: false,
            content_type: ActiveContentType::None,
            mode: AppMode::ImageViewer,
            is_fullscreen: false,
            fullscreen_hud_visible: false,
            is_dragging_files: false,
            hovered_drop_files: Vec::new(),
            top_bar_anim: 0.0,
            top_bar_target: 0.0,
            bottom_hud_anim: 1.0,
            bottom_hud_target: 1.0,
            last_mouse_activity: Instant::now(),
            last_cursor_pos: (0.0, 0.0),
            cursor_hidden: false,
            last_ui_tick: None,
            key_scroll_down_held: false,
            key_scroll_up_held: false,
            key_scroll_shift: false,
            doc_wheel_target_y: None,
            page_jump_editing: false,
            page_jump_input: String::new(),
            page_jump_input_id: iced::widget::text_input::Id::new("aether_page_jump_input"),
            anonymous_mode,
            tracker,
            last_tracker_save: Instant::now(),
            last_zoom_save: Instant::now(),
            last_reading_session: None,
            nav_back_stack: Vec::new(),
            nav_forward_stack: Vec::new(),
            is_replaying_nav: false,
            find_manga_roots: find_cfg.manga_roots,
            find_novel_roots: find_cfg.novel_roots,
            find_custom_posters: find_cfg.custom_posters,
            find_favorites,
            find_hidden,
            dark_mode_job: None,
            migration_status: None,
            home_tab: HomeTab::ReadingNow,
            library_section: LibrarySection::Manga,
            home_selected_root: None,
            home_catalog_filter: HomeCatalogFilter::All,
            home_sidebar_collapsed: false,
            home_pinned_expanded: true,
            home_libraries_expanded: true,
            home_search_query: String::new(),
            history_search_query: String::new(),
            history_page: 0,
            history_filter_work: None,
            history_filter_volume: None,
            history_filter_number: String::new(),
            history_select_mode: false,
            history_selected: HashSet::new(),
            history_io_status: None,
            archive_sub_tab: ArchiveSubTab::Series,
            mummified_store: aether_core::MummifiedStore::load(),
            mummified_covers: HashMap::new(),
            mummified_inflight_covers: HashSet::new(),
            mummify_in_progress: false,
            mummify_status: None,
            endless_next: None,
            endless_next_loading_idx: None,
            home_catalog: Vec::new(),
            home_archived_catalog: Vec::new(),
            home_next_up: Vec::new(),
            last_sync_mtimes: (0, 0, 0),
            home_new_chapters: Vec::new(),
            home_series_covers: HashMap::new(),
            home_inflight_covers: HashSet::new(),
            home_chapter_covers: HashMap::new(),
            home_inflight_chapter_covers: HashSet::new(),
            history_covers: HashMap::new(),
            history_inflight_covers: HashSet::new(),
            doc_dark_mode: false,
            home_bg_handle: None,
            home_bg_gen: 0,
            view_slide_x: 0.0,
            view_slide_y: 0.0,
            view_slide_start: (0.0, 0.0),
            view_slide_progress: 1.0,
            manga_server_running: false,
            manga_server_url: crate::server::lan_url(config.manga_server_port),
            manga_server_error: None,
            manga_server_notice: None,
            manga_server_shutdown: None,
            scheduler,
            gpu_manager,
            image_engine,
            ocr_engine,
            library_root: None,
            library_items: Vec::new(),
            current_library_index: None,
            library_covers: LruCache::new(cover_cap),
            library_blurred_covers: LruCache::new(cover_cap),
            library_inflight_covers: HashSet::new(),
            library_inflight_blurred: HashSet::new(),
            library_failed_covers: HashSet::new(),
            library_select_mode: false,
            library_selected: HashSet::new(),
            library_selection_anchor: None,
            context_menu: None,
            library_cover_semaphore: Arc::new(Semaphore::new(6)),
            library_filter: String::new(),
            library_filter_mode: match config.default_grid_filter {
                aether_core::DefaultGridFilter::All => LibraryFilterMode::All,
                aether_core::DefaultGridFilter::Unread => LibraryFilterMode::Unread,
            },
            cached_filtered_library_indices: Vec::new(),
            last_scheduled_lib_range: None,
            library_scroll_y: 0.0,
            library_wheel_target_y: None,
            library_vp_size: (config.window_width as f32, (config.window_height as f32 - HEADER_HEIGHT - 124.0).max(200.0)),
            library_pending_autoscroll: None,
            directory_files: Vec::new(),
            current_index: 0,
            image_thumbs: HashMap::new(),
            inflight_image_thumbs: HashSet::new(),
            base_frame: None,
            active_frame: None,
            active_surface: None,
            base_surface: None,
            status_message: "Ready — Drop files or press Ctrl+O".to_string(),
            error_banner: None,
            zoom_scale: 1.0,
            pan_x: 0.0,
            pan_y: 0.0,
            window_width: config.window_width as f32,
            window_height: config.window_height as f32,
            doc_vp_width: config.window_width as f32,
            doc_vp_height: config.window_height as f32,
            editor_tab: EditorTab::CropAndTransform,
            crop_overlay_enabled: true,
            compare_original: false,
            edit_pipeline: NonDestructivePipeline::new(),
            crop_aspect: AspectRatioPreset::Freeform,
            interactive_crop_rect: None,
            resize_w_val: 1920,
            resize_h_val: 1080,
            resize_keep_aspect: true,
            resize_filter: ResampleFilter::Lanczos3,
            export_format: ExportFormatChoice::Png,
            export_quality: 92,
            doc_id: 0,
            active_doc_id: Arc::new(AtomicU64::new(0)),
            active_doc_center: Arc::new(AtomicUsize::new(0)),
            doc_layout_mode: DocumentLayoutMode::ContinuousVertical,
            doc_scroll_y: 0.0,
            doc_scroll_velocity: 0.0,
            doc_zoom: 1.0,
            doc_pan_x: 0.0,
            doc_rotation_deg: 0,
            doc_page_gap: 12.0,
            doc_is_scrubbing: false,
            doc_last_zoom_instant: None,
            doc_last_tick_instant: None,
            doc_page_textures: HashMap::new(),
            doc_inflight_pages: HashSet::new(),
            doc_aspect_overrides: BTreeMap::new(),
            doc_render_semaphore: Arc::new(Semaphore::new(3)),
            doc_thumb_semaphore: Arc::new(Semaphore::new(2)),
            doc_thumbs: LruCache::new(thumb_cap),
            doc_thumb_view_map: HashMap::new(),
            doc_inflight_thumbs: HashSet::new(),
            sidebar_tab: SidebarTab::Pages,
            sidebar_scroll_ratio: 0.0,
            pdf_doc: None,
            pdf_page_index: 0,
            pdf_page_input: "1".into(),
            doc_outline: Vec::new(),
            doc_search_query: String::new(),
            doc_search_hits: Vec::new(),
            doc_search_current: 0,
            doc_search_running: false,
            search_cancel_token: None,
            cbz_doc: None,
            cbz_page_index: 0,
            ocr_running: false,
            ocr_result: None,
            selected_ocr_block: None,
            selected_ocr_words: HashSet::new(),
            config,
        };

        app.refresh_home_catalog();

        let cli_paths: Vec<PathBuf> = env::args()
            .skip(1)
            .filter(|a| !a.starts_with("--"))
            .map(PathBuf::from)
            .filter(|p| p.exists() && p.file_name().and_then(|s| s.to_str()) != Some("View"))
            .collect();

        let mut boot_tasks = Vec::new();
        if app.config.home_bg_image_path.is_some() {
            boot_tasks.push(app.schedule_home_bg_rebuild());
        }
        if app.config.manga_server_autostart == aether_core::ServerAutoStart::WithSystem {
            let port = app.config.manga_server_port.max(1024);
            let url = crate::server::lan_url(port);
            boot_tasks.push(Task::perform(
                async move {
                    tokio::net::TcpStream::connect(("127.0.0.1", port))
                        .await
                        .is_ok()
                },
                move |alive| Message::MangaServerStatusChanged {
                    running: alive,
                    url: url.clone(),
                    error: None,
                },
            ));
        } else if app.config.manga_server_enabled
            || app.config.manga_server_autostart == aether_core::ServerAutoStart::WithApp
        {
            boot_tasks.push(app.start_manga_server());
        }

        if let Some(first) = cli_paths.first() {
            let task = if first.is_dir() {
                app.open_directory(first)
            } else {
                app.load_path_command(first.clone())
            };
            boot_tasks.push(task);
            return (app, Task::batch(boot_tasks));
        }

        boot_tasks.push(app.schedule_home_tracked_covers());
        (app, Task::batch(boot_tasks))
    }

    pub const fn home_tab_order(tab: HomeTab) -> i32 {
        match tab {
            HomeTab::ReadingNow => 0,
            HomeTab::Favorites => 1,
            HomeTab::Search => 2,
            HomeTab::AllManga => 3,
            HomeTab::History => 4,
            HomeTab::Archive => 5,
        }
    }

    pub const fn library_section_order(sec: LibrarySection) -> i32 {
        match sec {
            LibrarySection::Manga => 0,
            LibrarySection::Novels => 1,
        }
    }

    /// Starts a pre-calculated GPU-clipped directional slide transition inside the right pane.
    /// `(start_x, start_y)` is the initial offset; cubic ease-out smoothly lands at `(0, 0)`.
    pub fn trigger_slide_transition(&mut self, start_x: f32, start_y: f32) {
        if start_x.abs() < 1.0 && start_y.abs() < 1.0 {
            return;
        }
        self.view_slide_start = (start_x, start_y);
        self.view_slide_x = start_x;
        self.view_slide_y = start_y;
        self.view_slide_progress = 0.0;
        self.last_ui_tick = Some(Instant::now());
    }

    pub fn sync_palette_and_save(&mut self) {
        self.palette = UiPalette::from_config(self.config.ui_theme, self.config.accent_rgb);
        let _ = self.config.save();
    }

    pub fn is_viewer_overlay_mode(&self) -> bool {
        matches!(
            self.content_type,
            ActiveContentType::Image | ActiveContentType::Pdf | ActiveContentType::Cbz
        )
    }

    pub fn is_auto_hide_mode(&self) -> bool {
        self.is_viewer_overlay_mode()
            && !self.show_settings_modal
            && !self.show_diagnostics_modal
            && !matches!(self.mode, AppMode::ImageEditor | AppMode::OcrInspector)
    }

    pub fn set_cursor_hidden_state(&mut self, hidden: bool) {
        if self.cursor_hidden != hidden {
            self.cursor_hidden = hidden;
            iced_winit::set_cursor_hidden(hidden);
        }
    }

    /// Wakes ONLY the bottom HUD pills and OS cursor on mouse movement.
    /// Top bar is strictly hover-only (controlled by `update_top_bar_hover`).
    pub fn wake_bottom_hud_and_cursor(&mut self) {
        self.last_mouse_activity = Instant::now();
        self.bottom_hud_target = 1.0;
        self.set_cursor_hidden_state(false);
    }

    pub fn update_top_bar_hover(&mut self, x: f32, y: f32) {
        if !self.is_auto_hide_mode() {
            self.top_bar_target = 1.0;
            return;
        }
        if self.doc_is_scrubbing {
            self.top_bar_target = 0.0;
            return;
        }
        let right_guard = if matches!(
            self.content_type,
            ActiveContentType::Pdf | ActiveContentType::Cbz
        ) {
            self.window_width - 76.0
        } else {
            f32::INFINITY
        };
        if self.top_bar_target > 0.5 {
            if y > HEADER_HEIGHT + 12.0 {
                self.top_bar_target = 0.0;
            }
        } else if y <= HEADER_HEIGHT && x < right_guard {
            self.top_bar_target = 1.0;
        }
    }

    pub fn hide_hud_and_cursor_for_reading(&mut self) {
        if self.is_auto_hide_mode() && !self.page_jump_editing {
            self.bottom_hud_target = 0.0;
            if self.last_cursor_pos.1 > HEADER_HEIGHT + 12.0 {
                self.top_bar_target = 0.0;
            }
            self.set_cursor_hidden_state(true);
        }
    }

    pub fn is_cursor_over_chrome(&self, x: f32, y: f32) -> bool {
        if self.top_bar_target > 0.5 && y <= HEADER_HEIGHT + 12.0 {
            return true;
        }
        if y >= (self.window_height - 58.0).max(HEADER_HEIGHT) {
            return true;
        }
        if self.config.show_sidebar && x <= LEFT_SIDEBAR_WIDTH + 6.0 {
            return true;
        }
        let right_open = self.config.show_info_panel
            || matches!(self.mode, AppMode::ImageEditor | AppMode::OcrInspector);
        if right_open && x >= (self.window_width - RIGHT_PANEL_WIDTH - 6.0).max(0.0) {
            return true;
        }
        false
    }

    pub fn title(&self) -> String {
        match self.content_type {
            ActiveContentType::Library => {
                if let Some(root) = &self.library_root {
                    let name = root
                        .file_name()
                        .map(|s| s.to_string_lossy().to_string())
                        .unwrap_or_else(|| "Library".into());
                    return format!("{} ({} items) — AetherView", name, self.library_items.len());
                }
            }
            ActiveContentType::Pdf => {
                if let Some(pdf) = &self.pdf_doc {
                    return format!(
                        "{} ({}/{}) — AetherView",
                        pdf.title,
                        self.pdf_page_index + 1,
                        pdf.page_count()
                    );
                }
            }
            ActiveContentType::Cbz => {
                if let Some(cbz) = &self.cbz_doc {
                    let name = cbz
                        .archive_path
                        .file_name()
                        .map(|s| s.to_string_lossy().to_string())
                        .unwrap_or_else(|| "Comic.cbz".into());
                    return format!(
                        "{} ({}/{}) — AetherView",
                        name,
                        self.cbz_page_index + 1,
                        cbz.page_count()
                    );
                }
            }
            ActiveContentType::Image => {
                if let Some(frame) = &self.active_frame {
                    return format!(
                        "{} ({}×{}) — AetherView",
                        frame.metadata.file_name, frame.width, frame.height
                    );
                }
            }
            ActiveContentType::None => {}
        }
        "AetherView".to_string()
    }

    pub fn theme(&self) -> Theme {
        resolve_iced_theme(self.palette)
    }

    /// Full edge-to-edge viewport size: in viewer modes the top bar overlays the canvas so the
    /// image/PDF always fills 100% of the window height!
    pub fn effective_viewport_size(&self) -> (f32, f32) {
        if self.is_fullscreen {
            return (self.window_width.max(64.0), self.window_height.max(64.0));
        }
        let sidebar_w = if self.config.show_sidebar && self.is_viewer_overlay_mode() {
            LEFT_SIDEBAR_WIDTH
        } else {
            0.0
        };
        let right_w = if self.is_viewer_overlay_mode()
            && (self.config.show_info_panel
                || matches!(self.mode, AppMode::ImageEditor | AppMode::OcrInspector))
        {
            RIGHT_PANEL_WIDTH
        } else {
            0.0
        };
        let header_h = if self.is_viewer_overlay_mode() {
            0.0
        } else {
            HEADER_HEIGHT
        };
        let vp_w = (self.window_width - sidebar_w - right_w).max(120.0);
        let vp_h = (self.window_height - header_h).max(120.0);
        (vp_w, vp_h)
    }

    pub fn current_doc_page_count(&self) -> usize {
        match self.content_type {
            ActiveContentType::Pdf => self.pdf_doc.as_ref().map(|d| d.page_count()).unwrap_or(0),
            ActiveContentType::Cbz => self.cbz_doc.as_ref().map(|d| d.page_count()).unwrap_or(0),
            _ => 0,
        }
    }

    pub fn current_doc_page_index(&self) -> usize {
        match self.content_type {
            ActiveContentType::Pdf => self.pdf_page_index,
            ActiveContentType::Cbz => self.cbz_page_index,
            _ => 0,
        }
    }

    pub fn set_current_doc_page_index(&mut self, idx: usize) {
        let count = self.current_doc_page_count();
        if count == 0 {
            return;
        }
        let clamped = idx.min(count - 1);
        match self.content_type {
            ActiveContentType::Pdf => {
                self.pdf_page_index = clamped;
                self.pdf_page_input = (clamped + 1).to_string();
            }
            ActiveContentType::Cbz => {
                self.cbz_page_index = clamped;
            }
            _ => {}
        }
    }

    pub fn trigger_auto_fit(&mut self) {
        self.zoom_mode = ZoomMode::FitWindow;
        self.pan_x = 0.0;
        self.pan_y = 0.0;
    }

    pub fn subscription(&self) -> Subscription<Message> {
        let events = iced::event::listen_with(|event, status, _window_id| match event {
            iced::Event::Window(iced::window::Event::FileHovered(path)) => {
                Some(Message::FileHovered(path))
            }
            iced::Event::Window(iced::window::Event::FileDropped(path)) => {
                Some(Message::FileDropped(path))
            }
            iced::Event::Window(iced::window::Event::FilesHoveredLeft) => {
                Some(Message::FilesHoveredLeft)
            }
            iced::Event::Window(iced::window::Event::Resized(size)) => {
                Some(Message::WindowResized(size.width, size.height))
            }
            iced::Event::Window(iced::window::Event::Unfocused) => Some(Message::WindowUnfocused),
            iced::Event::Mouse(iced::mouse::Event::CursorMoved { position }) => {
                Some(Message::MouseMovedOnWindow(position.x, position.y))
            }
            iced::Event::Mouse(iced::mouse::Event::ButtonPressed(
                iced::mouse::Button::Back | iced::mouse::Button::Other(8),
            )) => Some(Message::NavigateBack),
            iced::Event::Mouse(iced::mouse::Event::ButtonPressed(
                iced::mouse::Button::Forward | iced::mouse::Button::Other(9),
            )) => Some(Message::NavigateForward),
            iced::Event::Keyboard(iced::keyboard::Event::KeyPressed { key, modifiers, .. })
                if status == iced::event::Status::Ignored =>
            {
                if modifiers.command()
                    && modifiers.alt()
                    && matches!(
                        key.as_ref(),
                        iced::keyboard::Key::Character("s") | iced::keyboard::Key::Character("S")
                    )
                {
                    return Some(Message::ToggleSettingsModal);
                }
                if modifiers.command()
                    && !modifiers.alt()
                    && !modifiers.shift()
                    && matches!(
                        key.as_ref(),
                        iced::keyboard::Key::Character("a") | iced::keyboard::Key::Character("A")
                    )
                {
                    return Some(Message::LibrarySelectAll);
                }
                if !modifiers.command()
                    && !modifiers.alt()
                    && modifiers.shift()
                    && matches!(
                        key.as_ref(),
                        iced::keyboard::Key::Character("d") | iced::keyboard::Key::Character("D")
                    )
                {
                    return Some(Message::ToggleDocDarkMode);
                }
                if !modifiers.command() && !modifiers.alt() {
                    match key.as_ref() {
                        iced::keyboard::Key::Named(iced::keyboard::key::Named::ArrowDown)
                        | iced::keyboard::Key::Character("j")
                        | iced::keyboard::Key::Character("J") => {
                            return Some(Message::KeyScrollDown(true));
                        }
                        iced::keyboard::Key::Named(iced::keyboard::key::Named::ArrowUp)
                        | iced::keyboard::Key::Character("k")
                        | iced::keyboard::Key::Character("K") => {
                            return Some(Message::KeyScrollUp(true));
                        }
                        _ => {}
                    }
                }
                crate::widgets::image_viewport::InteractiveViewport::map_key_to_message(
                    key, modifiers,
                )
            }
            iced::Event::Keyboard(iced::keyboard::Event::KeyReleased { key, .. }) => {
                match key.as_ref() {
                    iced::keyboard::Key::Named(iced::keyboard::key::Named::ArrowDown)
                    | iced::keyboard::Key::Character("j")
                    | iced::keyboard::Key::Character("J") => Some(Message::KeyScrollDown(false)),
                    iced::keyboard::Key::Named(iced::keyboard::key::Named::ArrowUp)
                    | iced::keyboard::Key::Character("k")
                    | iced::keyboard::Key::Character("K") => Some(Message::KeyScrollUp(false)),
                    _ => None,
                }
            }
            _ => None,
        });

        let wayland_dnd = Subscription::run(wayland_dnd_stream);

        let needs_tick = (self.top_bar_anim - self.top_bar_target).abs() > 0.002
            || (self.bottom_hud_anim - self.bottom_hud_target).abs() > 0.002
            || self.view_slide_progress < 1.0
            || self.dark_mode_job.is_some()
            || self.library_wheel_target_y.is_some()
            || self.key_scroll_down_held
            || self.key_scroll_up_held
            || self.doc_scroll_velocity.abs() > 1.0
            || self.doc_wheel_target_y.is_some()
            || self
                .doc_last_zoom_instant
                .map(|t| t.elapsed().as_millis() < 200)
                .unwrap_or(false);

        let ticker = if needs_tick {
            iced::window::frames().map(|_| Message::TickUi)
        } else {
            Subscription::none()
        };

        let idle_timer = if self.is_auto_hide_mode()
            && !self.page_jump_editing
            && (!self.cursor_hidden || self.bottom_hud_target > 0.5)
        {
            iced::time::every(Duration::from_millis(150)).map(|_| Message::CheckIdleTimeout)
        } else {
            Subscription::none()
        };

        let bg_sync_timer = if matches!(
            self.content_type,
            ActiveContentType::None | ActiveContentType::Library
        ) {
            iced::time::every(Duration::from_secs(6)).map(|_| Message::BackgroundSyncTick)
        } else {
            Subscription::none()
        };

        Subscription::batch(vec![events, wayland_dnd, ticker, idle_timer, bg_sync_timer])
    }

    pub fn selected_ocr_text_joined(&self) -> String {
        let Some(res) = &self.ocr_result else {
            return String::new();
        };
        if self.selected_ocr_words.is_empty() {
            return res.full_text.clone();
        }
        let mut block_parts = Vec::new();
        for block in &res.blocks {
            let mut words = Vec::new();
            for (wi, w) in block.words.iter().enumerate() {
                if self.selected_ocr_words.contains(&(block.id, wi)) {
                    words.push(w.text.as_str());
                }
            }
            if !words.is_empty() {
                block_parts.push(words.join(" "));
            }
        }
        block_parts.join("\n")
    }
}

fn wayland_dnd_stream() -> impl iced::futures::Stream<Item = Message> {
    iced::stream::channel(16, |mut output| async move {
        let mut rx = subscribe_wayland_dnd();
        while let Some(ev) = rx.recv().await {
            let _ = output.send(Message::WaylandDnd(ev)).await;
        }
        std::future::pending::<()>().await;
    })
}
