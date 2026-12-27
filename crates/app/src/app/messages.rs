use aether_core::{AppMode, DecodedFrame, UiThemePreset, ZoomMode};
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
    ImageFolder,
}

impl LibraryItemKind {
    pub fn badge(self) -> &'static str {
        match self {
            Self::Cbz => "CBZ",
            Self::Pdf => "PDF",
            Self::ImageFolder => "FOLDER",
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
    pub title: String,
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
    pub saved_page: Option<usize>,
    pub total_pages: Option<usize>,
    pub completed: bool,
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

#[derive(Debug, Clone)]
pub enum Message {
    // Files & Directories
    RequestOpenFiles,
    RequestOpenDirectory,
    FilesSelected(Option<Vec<PathBuf>>),
    DirectorySelected(Option<PathBuf>),

    // Folder Library & Chapter Navigation (CBZ / PDF / Image Folders)
    GoHome,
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
    ReturnToLibrary,
    ResumeReading,
    ToggleTrackCurrentFolder,
    ToggleChapterRead(usize),
    SetLibraryFilterMode(LibraryFilterMode),
    OpenLibraryItem(usize),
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
    SetAccentRgb([u8; 3]),
    SetAccentHsv { h: f32, s: f32, v: f32 },
    SetAccentR(u8),
    SetAccentG(u8),
    SetAccentB(u8),
    ResetAppearance,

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
