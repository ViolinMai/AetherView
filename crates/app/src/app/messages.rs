use aether_core::{
    AppMode, DecodedFrame, DefaultGridFilter, HomeBgFitMode, ServerAutoStart, UiFontStyle,
    UiThemePreset, ZoomMode,
};
use aether_editing::{AspectRatioPreset, EditOperation, ExportFormatChoice, ResampleFilter};
use aether_ocr::OcrDocumentResult;
use aether_pdf::PdfSearchHit;
use aether_platform::WaylandDndEvent;
use bytes::Bytes;
use std::collections::HashSet;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveContentType {
    None,
    Library,
    Image,
    Pdf,
    Cbz,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LibraryItemKind {
    Cbz,
    Pdf,
    Epub,
    ImageFolder,
    SubFolder,
}

impl LibraryItemKind {
    pub fn badge(self) -> &'static str {
        match self {
            Self::Cbz => "CBZ",
            Self::Pdf => "PDF",
            Self::Epub => "EPUB",
            Self::ImageFolder => "FOLDER",
            Self::SubFolder => "FOLDER",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LibraryFilterMode {
    All,
    Unread,
    Read,
}

#[derive(Debug, Clone)]
pub struct LastReadingSession {
    pub chapter_index: Option<usize>,
    pub path: PathBuf,
    pub page_index: usize,
    pub total_pages: usize,
}

#[derive(Debug, Clone)]
pub struct LibraryEntry {
    pub path: PathBuf,
    pub chapter_key: String,
    pub chapter_badge: String,
    pub title: String,
    pub kind: LibraryItemKind,
    pub file_size_bytes: u64,
    pub saved_page: Option<usize>,
    pub total_pages: Option<usize>,
    pub completed: bool,
    pub is_new: bool,
    pub is_favorite: bool,
    pub sub_completed: usize,
    pub sub_total: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LibrarySection {
    #[default]
    Manga,
    Novels,
}

#[derive(Debug, Clone)]
pub enum ContextMenuTarget {
    Series(PathBuf),
    Chapter(usize),
    HomeChapter {
        folder_path: PathBuf,
        chapter_path: PathBuf,
        title: String,
        completed: bool,
    },
}

#[derive(Debug, Clone)]
pub struct ContextMenuState {
    pub pos: (f32, f32),
    pub target: ContextMenuTarget,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NavLocation {
    Home {
        section: LibrarySection,
        tab: HomeTab,
        selected_root: Option<PathBuf>,
    },
    Library(PathBuf),
    File {
        folder: Option<PathBuf>,
        path: PathBuf,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DocumentLayoutMode {
    ContinuousVertical,
    SinglePage,
    TwoPageSpread,
}

impl DocumentLayoutMode {
    pub fn next(self) -> Self {
        match self {
            Self::ContinuousVertical => Self::SinglePage,
            Self::SinglePage => Self::TwoPageSpread,
            Self::TwoPageSpread => Self::ContinuousVertical,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::ContinuousVertical => "Scroll",
            Self::SinglePage => "Single",
            Self::TwoPageSpread => "Spread",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditorTab {
    CropAndTransform,
    Adjust,
    ResizeAndExport,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SidebarTab {
    Pages,
    Outline,
    Search,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HomeTab {
    #[default]
    ReadingNow,
    Favorites,
    Search,
    AllManga,
    History,
    Archive,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ArchiveSubTab {
    #[default]
    Series,
    Mummified,
}

#[derive(Clone)]
pub struct EndlessNextChapter {
    pub library_index: usize,
    pub path: PathBuf,
    pub title: String,
    pub cbz_doc: Option<aether_archive::CbzDocument>,
    pub pdf_doc: Option<aether_pdf::PdfDocumentHandle>,
    pub page_count: usize,
    pub default_aspect: f32,
    pub aspect_overrides: std::collections::BTreeMap<usize, f32>,
    pub page_textures: std::collections::HashMap<usize, (u32, aether_gpu::CachedGpuSurface)>,
    pub is_cbz: bool,
}

impl std::fmt::Debug for EndlessNextChapter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EndlessNextChapter")
            .field("library_index", &self.library_index)
            .field("path", &self.path)
            .field("title", &self.title)
            .field("page_count", &self.page_count)
            .field("is_cbz", &self.is_cbz)
            .finish()
    }
}

#[derive(Debug, Clone)]
pub struct NewChapterBatch {
    pub folder_path: PathBuf,
    pub folder_name: String,
    pub latest_chapter_path: PathBuf,
    pub badge: String,
    pub headline: String,
    pub newest_ts: u64,
}

#[derive(Debug, Clone)]
pub struct NextUpItem {
    pub folder_path: PathBuf,
    pub folder_name: String,
    pub chapter_path: PathBuf,
    pub chapter_title: String,
    pub last_finished_title: String,
    pub updated_at: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HomeCatalogFilter {
    #[default]
    All,
    Pinned,
    InProgress,
    Unread,
}

#[derive(Debug, Clone)]
pub struct MangaWorkSummary {
    pub folder_path: PathBuf,
    pub folder_key: String,
    pub display_name: String,
    pub root_label: String,
    pub pinned: bool,
    pub completed_count: usize,
    pub total_chapters: usize,
    pub updated_at: u64,
    pub has_in_progress: bool,
    pub is_favorite: bool,
    pub custom_poster: Option<PathBuf>,
}

#[derive(Debug, Clone)]
pub enum Message {
    // Files & Directories
    RequestOpenFiles,
    RequestOpenDirectory,
    FilesSelected(Option<Vec<PathBuf>>),
    DirectorySelected(Option<PathBuf>),

    // Folder Library & Chapter Navigation (CBZ / PDF / Image Folders)
    GoHome,
    RefreshHomeLibrary,
    SetLibrarySection(LibrarySection),
    SetHomeTab(HomeTab),
    SelectMangaRoot(Option<PathBuf>),
    SetHomeCatalogFilter(HomeCatalogFilter),
    ToggleHomeSidebar,
    ToggleHomePinnedExpanded,
    ToggleHomeLibrariesExpanded,
    HomeSearchChanged(String),
    HistorySearchChanged(String),
    HistoryPageChanged(usize),
    HistoryFilterWorkChanged(Option<String>),
    HistoryFilterVolumeChanged(Option<String>),
    HistoryFilterNumberChanged(String),
    HistoryClearFilters,
    ToggleHistorySelectMode,
    HistoryToggleSelectItem(String, String),
    HistorySelectAllVisible,
    HistoryClearSelection,
    HistoryDeleteSelected,
    HistoryMarkSelectedRead(bool),
    HistoryFilterBySelectedWork,
    ExportHistoryRequested,
    ExportHistoryDestination(Option<PathBuf>),
    ImportHistoryRequested,
    ImportHistorySelected(Option<PathBuf>),
    SetEndlessReading(bool),
    EndlessNextChapterReady {
        for_doc_id: u64,
        next: Option<EndlessNextChapter>,
    },
    SetArchiveSubTab(ArchiveSubTab),
    MummifyCurrentChapter,
    MummifyFinished(Result<aether_core::MummifiedChapter, String>),
    OpenMummifiedChapter(String),
    DeleteMummifiedChapter(String),
    MummifiedCoverReady {
        id: String,
        width: u32,
        height: u32,
        rgba: Bytes,
    },
    MummifiedCoverFailed(String),
    TogglePinFolder(PathBuf),
    ToggleArchiveFolder(PathBuf),
    UnhidePath(PathBuf),
    UnhideAllPaths,
    SetSyncHomeBgToWeb(bool),
    BackgroundSyncTick,
    AddMangaRootFolder,
    MangaRootFolderSelected(Option<PathBuf>),
    RemoveMangaRootFolder(PathBuf),
    AddMangaWork,
    MangaWorkSelected(Option<PathBuf>),
    RemoveMangaWork(PathBuf),
    AddNovelRootFolder,
    NovelRootFolderSelected(Option<PathBuf>),
    RemoveNovelRootFolder(PathBuf),
    AddNovelWork,
    NovelWorkSelected(Option<PathBuf>),
    RemoveNovelWork(PathBuf),
    StartNovelDarkModeConvert(PathBuf),
    NovelDarkModeFinished {
        path: PathBuf,
        result: Result<(), String>,
    },
    CancelNovelDarkModeConvert,
    RestoreNovelLightMode(PathBuf),
    StartMigrateRoot(PathBuf),
    MigrateRootDestinationSelected {
        old_root: PathBuf,
        new_root: Option<PathBuf>,
    },
    ToggleDocDarkMode,
    SetNovelAutoDarkMode(bool),
    OpenChapterDirect {
        folder_path: PathBuf,
        chapter_path: PathBuf,
    },
    HomeChapterCoverReady {
        path: PathBuf,
        width: u32,
        height: u32,
        rgba: Bytes,
    },
    HomeChapterCoverFailed(PathBuf),
    OpenTrackedSeries {
        folder_path: PathBuf,
        resume_directly: bool,
    },
    UntrackFolderPath(PathBuf),
    HomeSeriesCoverReady {
        folder_key: String,
        width: u32,
        height: u32,
        rgba: Bytes,
    },
    HomeSeriesCoverFailed(String),
    HistoryThumbSaved {
        folder_key: String,
        chapter_key: String,
        thumb_file: String,
    },
    HistoryCoverReady {
        thumb_file: String,
        width: u32,
        height: u32,
        rgba: Bytes,
    },
    HistoryCoverFailed(String),
    ReturnToLibrary,
    NavigateUpLibraryFolder,
    ResumeReading,
    ToggleTrackCurrentFolder,
    ToggleChapterRead(usize),
    SetLibraryFilterMode(LibraryFilterMode),
    SetDefaultGridFilter(DefaultGridFilter),
    ToggleBlurUnreadCurrentFolder,
    LibraryBlurredCoverReady {
        path: PathBuf,
        width: u32,
        height: u32,
        rgba: Bytes,
    },
    OpenLibraryItem(usize),
    ToggleLibrarySelectMode,
    LibrarySelectItem {
        entry_index: usize,
        ctrl: bool,
        shift: bool,
    },
    LibrarySelectAll,
    LibraryClearSelection,
    OpenChapterContextMenu {
        entry_index: usize,
        shift: bool,
        x: f32,
        y: f32,
    },
    OpenSeriesContextMenu {
        folder_path: PathBuf,
    },
    OpenHomeChapterContextMenu {
        folder_path: PathBuf,
        chapter_path: PathBuf,
        title: String,
        completed: bool,
    },
    CloseContextMenu,
    ContextMarkChapterRead {
        entry_index: usize,
        completed: bool,
    },
    ContextMarkPathRead {
        folder_path: PathBuf,
        chapter_path: PathBuf,
        completed: bool,
    },
    ContextMarkSelectedRead(bool),
    ContextToggleFavorite(PathBuf),
    ContextHidePaths(Vec<PathBuf>),
    ContextDeleteChapters(Vec<PathBuf>),
    ContextOpenInFileManager(PathBuf),
    LibraryFilterChanged(String),
    LibraryScrollWheel(f64),
    LibraryScrollToY(f64),
    LibraryViewportBounds(f32, f32),
    LibraryVisibleRange {
        start: usize,
        end: usize,
    },
    LibraryCoverReady {
        path: PathBuf,
        width: u32,
        height: u32,
        rgba: Bytes,
    },
    LibraryCoverFailed(PathBuf),
    NextChapter,
    PrevChapter,

    // Interactive Bottom-Left Smart Page Jump
    StartPageJumpEdit,
    PageJumpInputChanged(String),
    PageJumpSubmit,
    CancelPageJumpEdit,

    // Window & Native Wayland Drag & Drop
    WindowResized(f32, f32),
    WindowUnfocused,
    MouseMovedOnWindow(f32, f32),
    KeyScrollDown(bool),
    KeyScrollUp(bool),
    CheckIdleTimeout,
    TickUi,
    WaylandDnd(WaylandDndEvent),
    FileHovered(PathBuf),
    FileDropped(PathBuf),
    FilesHoveredLeft,
    FullscreenCursorTop(bool),

    // Theme & Appearance Settings (Ctrl+Alt+S)
    ToggleSettingsModal,
    SetUiTheme(UiThemePreset),
    SetFontStyle(UiFontStyle),
    SetAccentRgb([u8; 3]),
    SetAccentHsv { h: f32, s: f32, v: f32 },
    SetAccentR(u8),
    SetAccentG(u8),
    SetAccentB(u8),
    ResetAppearance,
    ChooseHomeBgImage,
    HomeBgImageSelected(Option<PathBuf>),
    ClearHomeBgImage,
    SetHomeBgBlur(f32),
    SetHomeBgDim(f32),
    SetHomeBgFit(HomeBgFitMode),
    SetHomeBgCropX(f32),
    SetHomeBgCropY(f32),
    SetHomeBgCropW(f32),
    SetHomeBgCropH(f32),
    ResetHomeBgCrop,
    HomeBgReady {
        generation: u64,
        width: u32,
        height: u32,
        rgba: Bytes,
    },

    // Minimalist LAN Manga Server
    ToggleMangaServer,
    StopMangaServer,
    RestartMangaServer,
    ClearMangaServerPort,
    PickFreeMangaServerPort,
    SetMangaServerPort(u16),
    SetServerAutoStart(ServerAutoStart),
    CopyMangaServerUrl,
    MangaServerStatusChanged {
        running: bool,
        url: String,
        error: Option<String>,
    },

    // Image Decoding Lifecycle
    FullImageDecoded {
        generation: u64,
        frame: Result<DecodedFrame, String>,
    },
    ImageThumbReady {
        path: PathBuf,
        width: u32,
        height: u32,
        rgba: Bytes,
    },

    // Navigation, Modes & Global Chrome
    NavigateBack,
    NavigateForward,
    NextItem,
    PrevItem,
    SelectIndex(usize),
    SetMode(AppMode),
    ToggleSidebar,
    SetSidebarTab(SidebarTab),
    ToggleInfoPanel,
    ToggleDiagnosticsModal,
    ToggleFullscreen,
    HandleEscape,

    // Image Viewport Zoom & Strict In-Frame Pan
    ZoomIn,
    ZoomOut,
    ToggleFitOrActual,
    SetZoomMode(ZoomMode),
    ViewportZoomAt {
        scale: f32,
        pan_x: f32,
        pan_y: f32,
    },
    ViewportPan {
        pan_x: f32,
        pan_y: f32,
    },

    // GPU-Virtualized Document Viewport (PDF & CBZ — 300k+ pages)
    CycleDocLayoutMode,
    SetDocLayoutMode(DocumentLayoutMode),
    ToggleReadingDirection,
    ToggleDocGap,
    DocRotateCw,
    DocWheelScroll {
        delta_px: f64,
        vp_w: f32,
        vp_h: f32,
    },
    DocPanDelta {
        dx: f32,
        dy: f32,
        vp_w: f32,
        vp_h: f32,
    },
    DocZoomAt {
        factor: f32,
        cursor_x_rel: f32,
        cursor_y_rel: f32,
        vp_w: f32,
        vp_h: f32,
    },
    DocScrubStart,
    DocScrubToRatio(f64),
    DocScrubEnd,
    DocJumpToPage(usize),
    DocViewportBounds(f32, f32),
    DocPageRendered {
        doc_id: u64,
        page_index: usize,
        dpi: u32,
        rotation_deg: i32,
        frame: DecodedFrame,
    },
    DocPageRenderFailed {
        doc_id: u64,
        page_index: usize,
        dpi: u32,
    },
    DocThumbReady {
        doc_id: u64,
        page_index: usize,
        width: u32,
        height: u32,
        rgba: Bytes,
    },
    DocThumbFailed {
        doc_id: u64,
        page_index: usize,
    },
    TickDocPhysics,

    // Virtualized Sidebar
    SidebarScrollToRatio(f64),
    SidebarVisibleRange {
        start: usize,
        end: usize,
    },

    // PDF Structure, Outline & Search
    PdfMovePageUp(usize),
    PdfMovePageDown(usize),
    PdfDeletePage(usize),
    PdfJumpToPageInput(String),
    PdfJumpSubmit,
    PdfRequestSave,
    PdfSaveTo(Option<PathBuf>),
    OpenSearch,
    SearchQueryChanged(String),
    SearchSubmit,
    SearchFinished {
        doc_id: u64,
        hits: Vec<PdfSearchHit>,
    },
    SearchNextHit,
    SearchPrevHit,
    SearchJumpToHit(usize),

    // Revamped 3-Tab Image Editor
    SetEditorTab(EditorTab),
    ToggleCropOverlay(bool),
    ToggleCompareOriginal(bool),
    InteractiveCropChanged {
        x: u32,
        y: u32,
        w: u32,
        h: u32,
    },
    ScrubCropX(u32),
    ScrubCropY(u32),
    ScrubCropW(u32),
    ScrubCropH(u32),
    SetCropAspect(AspectRatioPreset),
    CommitCrop,
    ResetCropBoxToFull,
    ApplyEdit(EditOperation),
    SetBrightness(i32),
    SetContrast(i32),
    SetSaturation(i32),
    SetTemperature(i32),
    SetSharpen(i32),
    ToggleGrayscale,
    ToggleInvert,
    ToggleAutoEnhance,
    ResetAdjustments,
    ScrubResizeW(u32),
    ScrubResizeH(u32),
    ApplyResizePercent(u32),
    ToggleKeepAspect(bool),
    SetResizeFilter(ResampleFilter),
    ApplyResize,
    SetExportFormat(ExportFormatChoice),
    SetExportQuality(u32),
    UndoEdit,
    RedoEdit,
    ResetEdits,
    RequestSaveAs,
    SaveImageTo(Option<PathBuf>),

    // OCR Engine & Live Text Spotlight Selection
    RunOcrCurrent,
    CancelOcr,
    OcrFinished(Result<OcrDocumentResult, String>),
    SelectOcrBlock(usize),
    OcrSelectBlockWords(usize),
    OcrSetSelectedWords(HashSet<(usize, usize)>),
    OcrClearSelection,
    CycleOcrLanguage,
    CopyOcrSelection,
    CopyAllOcrText,
    RequestExportSearchablePdf,
    ExportSearchablePdfTo(Option<PathBuf>),
}
