use aether_core::{
    AetherError, AetherResult, ColorSpaceInfo, DecodedFrame, ExifSummary, ImageMetadata,
};
use bytes::Bytes;
use lopdf::{Document, Object};
use lru::LruCache;
use parking_lot::{Mutex, RwLock};
use std::collections::BTreeMap;
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use tokio_util::sync::CancellationToken;

/// Maximum pixel dimension for a rendered PDF page surface to prevent OOM on giant blueprints.
const MAX_RENDER_EDGE_PX: i32 = 4096;
/// Number of parallel native MuPDF worker contexts kept alive per open PDF document.
const MUPDF_POOL_SIZE: usize = 3;
/// Per-worker MuPDF store cache limit (64 MB).
const MUPDF_WORKER_STORE_BYTES: usize = 64 * 1024 * 1024;
/// Maximum number of rendered full pages retained in RAM LRU.
const PAGE_CACHE_CAPACITY: usize = 32;
/// Maximum number of tiny sidebar thumbnails retained in RAM LRU.
const THUMB_CACHE_CAPACITY: usize = 128;

#[derive(Debug, Clone)]
pub struct PdfOutlineEntry {
    pub level: usize,
    pub title: String,
    pub page_index: usize,
}

#[derive(Debug, Clone)]
pub struct PdfSearchHit {
    pub page_index: usize,
    /// Normalized `[x0, y0, x1, y1]` rectangles in `0.0..=1.0` page coordinates.
    pub boxes: Vec<[f32; 4]>,
}

#[cfg(has_libmupdf)]
mod ffi {
    use parking_lot::Mutex;
    use std::ffi::{CStr, CString};
    use std::os::raw::{c_char, c_float, c_int, c_void};
    use std::path::{Path, PathBuf};
    use std::ptr;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[repr(C)]
    pub struct AetherMuOutlineItem {
        pub level: c_int,
        pub page_index: c_int,
        pub title: *mut c_char,
    }

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    pub struct AetherMuHitBox {
        pub x0: c_float,
        pub y0: c_float,
        pub x1: c_float,
        pub y1: c_float,
    }

    unsafe extern "C" {
        fn aether_mu_open(path: *const c_char, max_store_bytes: usize) -> *mut c_void;
        fn aether_mu_close(h: *mut c_void);
        fn aether_mu_page_count(h: *const c_void) -> c_int;
        fn aether_mu_page_size(
            h: *mut c_void,
            page_index: c_int,
            out_w: *mut c_float,
            out_h: *mut c_float,
        ) -> c_int;
        fn aether_mu_render_page_rgba(
            h: *mut c_void,
            page_index: c_int,
            dpi: c_float,
            rotation_deg: c_int,
            max_edge_px: c_int,
            out_w: *mut u32,
            out_h: *mut u32,
            out_rgba: *mut *mut u8,
            out_len: *mut usize,
        ) -> c_int;
        fn aether_mu_free_buffer(ptr: *mut u8);
        fn aether_mu_load_outline(
            h: *mut c_void,
            out_items: *mut *mut AetherMuOutlineItem,
            out_count: *mut usize,
        ) -> c_int;
        fn aether_mu_free_outline(items: *mut AetherMuOutlineItem, count: usize);
        fn aether_mu_search_page(
            h: *mut c_void,
            page_index: c_int,
            needle: *const c_char,
            out_boxes: *mut AetherMuHitBox,
            max_boxes: c_int,
        ) -> c_int;
    }

    pub struct MuNativeHandle {
        ptr: *mut c_void,
    }

    // SAFETY: Each `MuNativeHandle` owns an isolated `fz_context` + `fz_document` and is
    // strictly guarded by a `Mutex` inside `MuWorkerPool`, so it is never used concurrently.
    unsafe impl Send for MuNativeHandle {}

    impl MuNativeHandle {
        pub fn open(path: &Path, max_store_bytes: usize) -> Option<Self> {
            use std::os::unix::ffi::OsStrExt;
            let c_path = CString::new(path.as_os_str().as_bytes()).ok()?;
            let ptr = unsafe { aether_mu_open(c_path.as_ptr(), max_store_bytes) };
            if ptr.is_null() {
                None
            } else {
                Some(Self { ptr })
            }
        }

        pub fn page_count(&self) -> usize {
            let n = unsafe { aether_mu_page_count(self.ptr) };
            n.max(0) as usize
        }

        pub fn page_size_pt(&mut self, page_index: usize) -> Option<(f32, f32)> {
            let mut w = 0.0_f32;
            let mut h = 0.0_f32;
            let rc = unsafe { aether_mu_page_size(self.ptr, page_index as c_int, &mut w, &mut h) };
            if rc == 0 && w > 0.0 && h > 0.0 {
                Some((w, h))
            } else {
                None
            }
        }

        pub fn render_page_rgba(
            &mut self,
            page_index: usize,
            dpi: f32,
            rotation_deg: i32,
            max_edge_px: i32,
        ) -> Result<(u32, u32, Vec<u8>), String> {
            let mut w = 0u32;
            let mut h = 0u32;
            let mut rgba_ptr: *mut u8 = ptr::null_mut();
            let mut len = 0usize;

            let rc = unsafe {
                aether_mu_render_page_rgba(
                    self.ptr,
                    page_index as c_int,
                    dpi,
                    rotation_deg as c_int,
                    max_edge_px as c_int,
                    &mut w,
                    &mut h,
                    &mut rgba_ptr,
                    &mut len,
                )
            };

            if rc != 0 || rgba_ptr.is_null() || len == 0 {
                return Err(format!("MuPDF failed to render page {}", page_index + 1));
            }

            let out = unsafe { std::slice::from_raw_parts(rgba_ptr, len).to_vec() };
            unsafe { aether_mu_free_buffer(rgba_ptr) };
            Ok((w, h, out))
        }

        pub fn load_outline(&mut self) -> Vec<super::PdfOutlineEntry> {
            let mut items_ptr: *mut AetherMuOutlineItem = ptr::null_mut();
            let mut count = 0usize;
            let rc = unsafe { aether_mu_load_outline(self.ptr, &mut items_ptr, &mut count) };
            if rc != 0 || items_ptr.is_null() || count == 0 {
                return Vec::new();
            }

            let mut out = Vec::with_capacity(count);
            unsafe {
                let slice = std::slice::from_raw_parts(items_ptr, count);
                for item in slice {
                    if item.page_index < 0 {
                        continue;
                    }
                    let title = if item.title.is_null() {
                        String::new()
                    } else {
                        CStr::from_ptr(item.title).to_string_lossy().into_owned()
                    };
                    out.push(super::PdfOutlineEntry {
                        level: item.level.max(0) as usize,
                        title,
                        page_index: item.page_index as usize,
                    });
                }
                aether_mu_free_outline(items_ptr, count);
            }
            out
        }

        pub fn search_page(
            &mut self,
            page_index: usize,
            needle: &str,
            max_boxes: usize,
        ) -> Vec<[f32; 4]> {
            let Ok(c_needle) = CString::new(needle) else {
                return Vec::new();
            };
            let cap = max_boxes.clamp(1, 256);
            let mut boxes = vec![AetherMuHitBox::default(); cap];
            let found = unsafe {
                aether_mu_search_page(
                    self.ptr,
                    page_index as c_int,
                    c_needle.as_ptr(),
                    boxes.as_mut_ptr(),
                    cap as c_int,
                )
            };
            if found <= 0 {
                return Vec::new();
            }
            boxes
                .into_iter()
                .take(found as usize)
                .map(|b| [b.x0, b.y0, b.x1, b.y1])
                .collect()
        }
    }

    impl Drop for MuNativeHandle {
        fn drop(&mut self) {
            if !self.ptr.is_null() {
                unsafe { aether_mu_close(self.ptr) };
                self.ptr = ptr::null_mut();
            }
        }
    }

    pub struct MuWorkerPool {
        path: PathBuf,
        slots: Vec<Mutex<Option<MuNativeHandle>>>,
        next_slot: AtomicUsize,
    }

    impl MuWorkerPool {
        pub fn new(path: PathBuf, initial: MuNativeHandle) -> Self {
            let mut slots = Vec::with_capacity(super::MUPDF_POOL_SIZE);
            slots.push(Mutex::new(Some(initial)));
            for _ in 1..super::MUPDF_POOL_SIZE {
                slots.push(Mutex::new(None));
            }
            Self {
                path,
                slots,
                next_slot: AtomicUsize::new(0),
            }
        }

        pub fn with_worker<T>(
            &self,
            f: impl FnOnce(&mut MuNativeHandle) -> Result<T, String>,
        ) -> Result<T, String> {
            let start = self.next_slot.fetch_add(1, Ordering::Relaxed) % self.slots.len();
            let mut chosen = start;
            let mut guard_opt = None;

            for offset in 0..self.slots.len() {
                let idx = (start + offset) % self.slots.len();
                if let Some(g) = self.slots[idx].try_lock() {
                    chosen = idx;
                    guard_opt = Some(g);
                    break;
                }
            }

            let mut guard = match guard_opt {
                Some(g) => g,
                None => self.slots[chosen].lock(),
            };

            if guard.is_none() {
                let h = MuNativeHandle::open(&self.path, super::MUPDF_WORKER_STORE_BYTES)
                    .ok_or_else(|| "Failed to open MuPDF worker context".to_string())?;
                *guard = Some(h);
            }

            let handle = guard.as_mut().expect("MuPDF worker initialized");
            f(handle)
        }
    }
}

/// High-performance PDF document handle engineered for 1 to 300,000+ pages.
///
/// Memory footprint for a 300,000-page PDF:
/// - `page_order`: `Vec<u32>` = ~1.2 MB
/// - `aspect_overrides`: sparse `BTreeMap<usize, f32>` = ~0 KB (only non-default pages stored)
/// - `rendered_cache`: strict LRU of 32 pages
/// - `thumb_cache`: strict LRU of 128 tiny thumbnails (~10 MB max)
#[derive(Clone)]
pub struct PdfDocumentHandle {
    pub path: PathBuf,
    pub title: String,
    /// Maps visible 0-based page index -> 1-based original PDF page number.
    pub page_order: Vec<u32>,
    pub default_width_pt: f32,
    pub default_height_pt: f32,
    pub default_aspect: f32,
    pub outline: Vec<PdfOutlineEntry>,
    pub is_modified: bool,
    pub active_engine_name: String,
    aspect_overrides: Arc<RwLock<BTreeMap<usize, f32>>>,
    #[cfg(has_libmupdf)]
    native_pool: Option<Arc<ffi::MuWorkerPool>>,
    rendered_cache: Arc<Mutex<LruCache<(u32, u32, i32), DecodedFrame>>>,
    thumb_cache: Arc<Mutex<LruCache<u32, (u32, u32, Bytes)>>>,
}

impl PdfDocumentHandle {
    /// Opens a PDF instantaneously (< 2–3ms) via in-process `libmupdf` (with CLI fallback),
    /// reads only page count, page 0 dimensions, and outline/TOC without scanning all pages.
    pub fn open(path: &Path) -> AetherResult<Self> {
        if !path.exists() {
            return Err(AetherError::PdfError(format!(
                "File does not exist: {}",
                path.display()
            )));
        }

        let title = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "Document.pdf".into());

        let cache_cap = NonZeroUsize::new(PAGE_CACHE_CAPACITY).expect("non-zero LRU capacity");
        let thumb_cap = NonZeroUsize::new(THUMB_CACHE_CAPACITY).expect("non-zero thumb capacity");

        #[cfg(has_libmupdf)]
        {
            if let Some(mut native) = ffi::MuNativeHandle::open(path, MUPDF_WORKER_STORE_BYTES) {
                let page_count = native.page_count();
                if page_count == 0 {
                    return Err(AetherError::PdfError(
                        "PDF document contains 0 pages".into(),
                    ));
                }

                let (pw, ph) = native.page_size_pt(0).unwrap_or((595.0, 842.0));
                let default_aspect = (pw / ph.max(1.0)).clamp(0.1, 10.0);
                let outline = native.load_outline();
                let page_order: Vec<u32> = (1..=(page_count as u32)).collect();
                let pool = Arc::new(ffi::MuWorkerPool::new(path.to_path_buf(), native));

                return Ok(Self {
                    path: path.to_path_buf(),
                    title,
                    page_order,
                    default_width_pt: pw,
                    default_height_pt: ph,
                    default_aspect,
                    outline,
                    is_modified: false,
                    active_engine_name: "MuPDF Native C Engine (In-Process)".to_string(),
                    aspect_overrides: Arc::new(RwLock::new(BTreeMap::new())),
                    native_pool: Some(pool),
                    rendered_cache: Arc::new(Mutex::new(LruCache::new(cache_cap))),
                    thumb_cache: Arc::new(Mutex::new(LruCache::new(thumb_cap))),
                });
            }
        }

        // Fallback when libmupdf is absent or could not open the file.
        let has_mutool = Command::new("mutool").arg("-v").output().is_ok();
        let engine_label = if has_mutool {
            "MuPDF (mutool CLI Fallback)"
        } else {
            "Poppler (pdftoppm Fallback)"
        };

        let (page_count, pw, ph) = Self::fast_probe_metadata_cli(path)?;
        if page_count == 0 {
            return Err(AetherError::PdfError(
                "PDF document contains 0 pages".into(),
            ));
        }

        let default_aspect = (pw / ph.max(1.0)).clamp(0.1, 10.0);
        let page_order: Vec<u32> = (1..=page_count).collect();

        Ok(Self {
            path: path.to_path_buf(),
            title,
            page_order,
            default_width_pt: pw,
            default_height_pt: ph,
            default_aspect,
            outline: Vec::new(),
            is_modified: false,
            active_engine_name: engine_label.to_string(),
            aspect_overrides: Arc::new(RwLock::new(BTreeMap::new())),
            #[cfg(has_libmupdf)]
            native_pool: None,
            rendered_cache: Arc::new(Mutex::new(LruCache::new(cache_cap))),
            thumb_cache: Arc::new(Mutex::new(LruCache::new(thumb_cap))),
        })
    }

    pub fn has_native_mupdf(&self) -> bool {
        #[cfg(has_libmupdf)]
        {
            self.native_pool.is_some()
        }
        #[cfg(not(has_libmupdf))]
        {
            false
        }
    }

    fn fast_probe_metadata_cli(path: &Path) -> AetherResult<(u32, f32, f32)> {
        let mut pages = 0u32;
        let mut pw = 595.0_f32;
        let mut ph = 842.0_f32;

        if let Ok(out) = Command::new("pdfinfo").arg(path).output() {
            if out.status.success() {
                let stdout = String::from_utf8_lossy(&out.stdout);
                for line in stdout.lines() {
                    if let Some(rest) = line.strip_prefix("Pages:") {
                        if let Ok(n) = rest.trim().parse::<u32>() {
                            pages = n;
                        }
                    } else if let Some(rest) = line.strip_prefix("Page size:") {
                        let parts: Vec<&str> = rest.split_whitespace().collect();
                        if parts.len() >= 3 && parts[1] == "x" {
                            if let (Ok(w), Ok(h)) =
                                (parts[0].parse::<f32>(), parts[2].parse::<f32>())
                            {
                                if w > 1.0 && h > 1.0 {
                                    pw = w;
                                    ph = h;
                                }
                            }
                        }
                    }
                }
                if pages > 0 {
                    return Ok((pages, pw, ph));
                }
            }
        }

        if let Ok(out) = Command::new("mutool").arg("info").arg(path).output() {
            if out.status.success() {
                let stdout = String::from_utf8_lossy(&out.stdout);
                for line in stdout.lines() {
                    if let Some(rest) = line.trim().strip_prefix("Pages:") {
                        if let Ok(n) = rest.trim().parse::<u32>() {
                            return Ok((n, pw, ph));
                        }
                    }
                }
            }
        }

        let doc = Document::load(path).map_err(|e| {
            AetherError::PdfError(format!("Failed to open PDF '{}': {}", path.display(), e))
        })?;
        Ok((doc.get_pages().len() as u32, pw, ph))
    }

    pub fn page_count(&self) -> usize {
        self.page_order.len()
    }

    pub fn original_page_number(&self, page_index: usize) -> Option<u32> {
        self.page_order.get(page_index).copied()
    }

    /// Returns `(width_pt, height_pt)` for `page_index` (falling back to page 0 dimensions).
    pub fn page_size_pt(&self, page_index: usize) -> (f32, f32) {
        let Some(&orig_num) = self.page_order.get(page_index) else {
            return (self.default_width_pt, self.default_height_pt);
        };
        #[cfg(has_libmupdf)]
        if let Some(pool) = &self.native_pool {
            if let Ok((w, h)) = pool.with_worker(|m| {
                m.page_size_pt(orig_num.saturating_sub(1) as usize)
                    .ok_or_else(|| "page_size_pt failed".to_string())
            }) {
                return (w, h);
            }
        }
        (self.default_width_pt, self.default_height_pt)
    }

    /// Renders a PDF page directly into raw RGBA pixels without storing it in the interactive LRU cache.
    /// Used by offline Dark Mode pre-processing so memory stays O(1) per page.
    pub fn render_page_rgba_sync(
        &self,
        page_index: usize,
        dpi: f32,
        rotation_deg: i32,
    ) -> AetherResult<(u32, u32, Vec<u8>)> {
        let orig_page_num = *self.page_order.get(page_index).ok_or_else(|| {
            AetherError::PdfError(format!("Page index {} out of range", page_index))
        })?;
        self.rasterize_raw(orig_page_num, dpi.clamp(72.0, 300.0), rotation_deg.rem_euclid(360))
    }

    pub fn page_aspect(&self, page_index: usize) -> f32 {
        self.aspect_overrides
            .read()
            .get(&page_index)
            .copied()
            .unwrap_or(self.default_aspect)
    }

    pub fn aspect_overrides_snapshot(&self) -> BTreeMap<usize, f32> {
        self.aspect_overrides.read().clone()
    }

    fn record_aspect(&self, page_index: usize, width: u32, height: u32, rotation_deg: i32) {
        if width == 0 || height == 0 {
            return;
        }
        // Store unrotated aspect ratio so layout rotation changes stay clean.
        let rot = rotation_deg.rem_euclid(360);
        let (uw, uh) = if rot == 90 || rot == 270 {
            (height, width)
        } else {
            (width, height)
        };
        let aspect = (uw as f32 / uh as f32).clamp(0.1, 10.0);
        if (aspect - self.default_aspect).abs() > 0.015 {
            self.aspect_overrides.write().insert(page_index, aspect);
        }
    }

    pub fn has_cached_page(&self, page_index: usize, dpi: u32, rotation_deg: i32) -> bool {
        let Some(&orig_num) = self.page_order.get(page_index) else {
            return false;
        };
        let clamped_dpi = dpi.clamp(72, 288);
        let rot = rotation_deg.rem_euclid(360);
        self.rendered_cache
            .lock()
            .contains(&(orig_num, clamped_dpi, rot))
    }

    pub fn move_page(&mut self, from_index: usize, to_index: usize) -> bool {
        if from_index >= self.page_order.len()
            || to_index >= self.page_order.len()
            || from_index == to_index
        {
            return false;
        }
        let orig = self.page_order.remove(from_index);
        self.page_order.insert(to_index, orig);
        self.aspect_overrides.write().clear();
        self.is_modified = true;
        true
    }

    pub fn delete_page(&mut self, index: usize) -> bool {
        if self.page_order.len() <= 1 || index >= self.page_order.len() {
            return false;
        }
        self.page_order.remove(index);
        self.aspect_overrides.write().clear();
        self.is_modified = true;
        true
    }

    pub fn save_reordered(&mut self, target_path: &Path) -> AetherResult<()> {
        let range_arg = self
            .page_order
            .iter()
            .map(u32::to_string)
            .collect::<Vec<_>>()
            .join(",");

        if let Ok(out) = Command::new("qpdf")
            .arg(&self.path)
            .arg("--pages")
            .arg(&self.path)
            .arg(&range_arg)
            .arg("--")
            .arg(target_path)
            .output()
        {
            if out.status.success() {
                self.rebind_saved_file(target_path);
                return Ok(());
            }
        }

        let mut doc = Document::load(&self.path)
            .map_err(|e| AetherError::PdfError(format!("Failed to load base PDF: {}", e)))?;

        let raw_pages = doc.get_pages();
        let pages_id = doc
            .catalog()
            .and_then(|cat| cat.get(b"Pages"))
            .and_then(|obj| obj.as_reference())
            .map_err(|e| {
                AetherError::PdfError(format!("Invalid PDF Catalog /Pages root: {}", e))
            })?;

        let mut new_kids = Vec::with_capacity(self.page_order.len());
        for &orig in &self.page_order {
            if let Some(&obj_id) = raw_pages.get(&orig) {
                new_kids.push(Object::Reference(obj_id));
            }
        }

        let count = new_kids.len() as i64;
        if let Ok(pages_dict) = doc.get_object_mut(pages_id).and_then(|o| o.as_dict_mut()) {
            pages_dict.set("Kids", Object::Array(new_kids));
            pages_dict.set("Count", Object::Integer(count));
        }

        doc.save(target_path)
            .map_err(|e| AetherError::PdfError(format!("Failed to write PDF: {}", e)))?;

        self.rebind_saved_file(target_path);
        Ok(())
    }

    fn rebind_saved_file(&mut self, target_path: &Path) {
        self.path = target_path.to_path_buf();
        self.is_modified = false;
        let count = self.page_order.len() as u32;
        self.page_order = (1..=count).collect();
        self.rendered_cache.lock().clear();
        self.thumb_cache.lock().clear();
        self.aspect_overrides.write().clear();
        #[cfg(has_libmupdf)]
        {
            if let Some(native) = ffi::MuNativeHandle::open(target_path, MUPDF_WORKER_STORE_BYTES)
            {
                self.native_pool = Some(Arc::new(ffi::MuWorkerPool::new(
                    target_path.to_path_buf(),
                    native,
                )));
            }
        }
    }

    /// Renders a PDF page into a zero-copy RGBA `Bytes` frame using the pooled in-process
    /// `libmupdf` C engine (1–5ms typical) with automatic fallback to `mutool`/`pdftoppm`.
    pub fn render_page_surface(
        &self,
        page_index: usize,
        dpi: u32,
        rotation_deg: i32,
    ) -> AetherResult<DecodedFrame> {
        let orig_page_num = *self.page_order.get(page_index).ok_or_else(|| {
            AetherError::PdfError(format!("Page index {} out of range", page_index))
        })?;

        let clamped_dpi = dpi.clamp(72, 288);
        let rot = rotation_deg.rem_euclid(360);
        let cache_key = (orig_page_num, clamped_dpi, rot);

        {
            let mut cache = self.rendered_cache.lock();
            if let Some(cached) = cache.get(&cache_key) {
                return Ok(cached.clone());
            }
        }

        let (width, height, rgba_vec) = self.rasterize_raw(orig_page_num, clamped_dpi as f32, rot)?;
        self.record_aspect(page_index, width, height, rot);

        let metadata = ImageMetadata {
            path: self.path.join(format!("page_{}", page_index + 1)),
            file_name: format!(
                "{} — Page {} / {}",
                self.title,
                page_index + 1,
                self.page_order.len()
            ),
            file_size_bytes: rgba_vec.len() as u64,
            width,
            height,
            format_name: format!("PDF ({})", self.active_engine_name),
            bit_depth: 8,
            has_alpha: false,
            is_animated: false,
            color_space: ColorSpaceInfo::Srgb,
            icc_profile_present: true,
            exif: ExifSummary::default(),
        };

        let frame = DecodedFrame {
            width,
            height,
            rgba_pixels: Bytes::from(rgba_vec),
            metadata,
            is_preview: false,
        };

        self.rendered_cache.lock().put(cache_key, frame.clone());
        Ok(frame)
    }

    /// Renders a tiny sidebar thumbnail (~160px wide) in < 1ms and caches it in a bounded LRU.
    pub fn render_thumbnail(
        &self,
        page_index: usize,
        max_width_px: u32,
    ) -> AetherResult<(u32, u32, Bytes)> {
        let orig_page_num = *self.page_order.get(page_index).ok_or_else(|| {
            AetherError::PdfError(format!("Page index {} out of range", page_index))
        })?;

        if let Some(hit) = self.thumb_cache.lock().get(&orig_page_num).cloned() {
            return Ok(hit);
        }

        let target_w = max_width_px.clamp(64, 320) as f32;
        let thumb_dpi = (target_w / self.default_width_pt.max(100.0) * 72.0).clamp(16.0, 48.0);
        let (w, h, rgba_vec) = self.rasterize_raw(orig_page_num, thumb_dpi, 0)?;
        self.record_aspect(page_index, w, h, 0);

        let out = (w, h, Bytes::from(rgba_vec));
        self.thumb_cache.lock().put(orig_page_num, out.clone());
        Ok(out)
    }

    /// Lightweight cover thumbnail decoder for library grids: opens a temporary 32 MB MuPDF handle,
    /// skips outline parsing / worker pool allocation / page_order vec, renders page 0, and drops.
    /// Falls back cleanly to `mutool draw` if native MuPDF fails on unusual/huge PDF pages.
    pub fn render_cover_thumbnail_fast(
        path: &Path,
        max_width_px: u32,
    ) -> AetherResult<(u32, u32, Bytes)> {
        let target_w = max_width_px.clamp(64, 480) as f32;
        #[cfg(has_libmupdf)]
        {
            if let Some(mut handle) = ffi::MuNativeHandle::open(path, 32 * 1024 * 1024) {
                if handle.page_count() > 0 {
                    let (pw, _ph) = handle.page_size_pt(0).unwrap_or((595.0, 842.0));
                    let thumb_dpi = (target_w / pw.max(100.0) * 72.0).clamp(8.0, 96.0);
                    let max_edge = (max_width_px.max(512) * 2).min(1280) as i32;
                    if let Ok((w, h, rgba_vec)) = handle.render_page_rgba(0, thumb_dpi, 0, max_edge)
                    {
                        return Ok((w, h, Bytes::from(rgba_vec)));
                    }
                }
            }
        }
        // Fallback: mutool draw CLI for edge-case/huge manga PDF covers
        let tmp_png = std::env::temp_dir().join(format!(
            "aether_pdf_cov_{}_{}.png",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        let draw_w = (max_width_px.clamp(120, 480)).to_string();
        let ok = std::process::Command::new("mutool")
            .args([
                "draw",
                "-F",
                "png",
                "-w",
                &draw_w,
                "-o",
                &tmp_png.to_string_lossy(),
                &path.to_string_lossy(),
                "1",
            ])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        if ok && tmp_png.is_file() {
            let decoded = image::open(&tmp_png).ok().map(|img| {
                let rgba = img.to_rgba8();
                let (w, h) = rgba.dimensions();
                (w, h, Bytes::from(rgba.into_raw()))
            });
            let _ = std::fs::remove_file(&tmp_png);
            if let Some(res) = decoded {
                return Ok(res);
            }
        } else {
            let _ = std::fs::remove_file(&tmp_png);
        }
        Self::open(path)?.render_thumbnail(0, max_width_px)
    }

    /// Searches a range of pages for `query` using MuPDF's native text search engine.
    /// Stops early if `cancel` is triggered or `max_hits` total matching pages are collected.
    pub fn search_range(
        &self,
        start_page: usize,
        end_page: usize,
        query: &str,
        max_hits: usize,
        cancel: &CancellationToken,
    ) -> Vec<PdfSearchHit> {
        let trimmed = query.trim();
        if trimmed.is_empty() {
            return Vec::new();
        }
        let end = end_page.min(self.page_order.len());
        let mut hits = Vec::new();

        #[cfg(has_libmupdf)]
        if let Some(pool) = &self.native_pool {
            for page_idx in start_page..end {
                if cancel.is_cancelled() || hits.len() >= max_hits {
                    break;
                }
                let orig_idx = self.page_order[page_idx].saturating_sub(1) as usize;
                let boxes = pool
                    .with_worker(|w| Ok(w.search_page(orig_idx, trimmed, 32)))
                    .unwrap_or_default();
                if !boxes.is_empty() {
                    hits.push(PdfSearchHit {
                        page_index: page_idx,
                        boxes,
                    });
                }
            }
        }

        let _ = (start_page, end, max_hits, cancel);
        hits
    }

    fn rasterize_raw(
        &self,
        orig_page_num: u32,
        dpi: f32,
        rotation_deg: i32,
    ) -> AetherResult<(u32, u32, Vec<u8>)> {
        #[cfg(has_libmupdf)]
        if let Some(pool) = &self.native_pool {
            let zero_idx = orig_page_num.saturating_sub(1) as usize;
            return pool
                .with_worker(|w| {
                    w.render_page_rgba(zero_idx, dpi, rotation_deg, MAX_RENDER_EDGE_PX)
                })
                .map_err(AetherError::PdfError);
        }

        let dpi_u = (dpi.round() as u32).clamp(36, 288);
        self.rasterize_via_mutool_ppm(orig_page_num, dpi_u)
            .or_else(|_| self.rasterize_via_pdftoppm(orig_page_num, dpi_u))
            .map_err(AetherError::PdfError)
    }

    fn rasterize_via_mutool_ppm(
        &self,
        page_num: u32,
        dpi: u32,
    ) -> Result<(u32, u32, Vec<u8>), String> {
        let page_str = page_num.to_string();
        let dpi_str = dpi.to_string();

        let output = Command::new("mutool")
            .args(["draw", "-F", "ppm", "-r", &dpi_str, "-o", "-"])
            .arg(&self.path)
            .arg(&page_str)
            .output()
            .map_err(|e| format!("mutool not found: {}", e))?;

        if !output.status.success() || output.stdout.is_empty() {
            return Err(String::from_utf8_lossy(&output.stderr).to_string());
        }

        Self::parse_p6_ppm_to_rgba(&output.stdout)
    }

    fn rasterize_via_pdftoppm(
        &self,
        page_num: u32,
        dpi: u32,
    ) -> Result<(u32, u32, Vec<u8>), String> {
        let page_str = page_num.to_string();
        let dpi_str = dpi.to_string();

        let output = Command::new("pdftoppm")
            .args([
                "-r",
                &dpi_str,
                "-f",
                &page_str,
                "-l",
                &page_str,
                "-singlefile",
            ])
            .arg(&self.path)
            .output()
            .map_err(|e| format!("pdftoppm failed (install `poppler`): {}", e))?;

        if !output.status.success() || output.stdout.is_empty() {
            return Err(String::from_utf8_lossy(&output.stderr).to_string());
        }

        Self::parse_p6_ppm_to_rgba(&output.stdout)
    }

    #[inline]
    fn parse_p6_ppm_to_rgba(data: &[u8]) -> Result<(u32, u32, Vec<u8>), String> {
        if data.len() < 12 || &data[0..2] != b"P6" {
            return Err("Invalid PPM header".into());
        }

        let mut pos = 2;
        let mut next_token = || -> Option<&[u8]> {
            while pos < data.len() {
                if data[pos] == b'#' {
                    while pos < data.len() && data[pos] != b'\n' {
                        pos += 1;
                    }
                } else if data[pos].is_ascii_whitespace() {
                    pos += 1;
                } else {
                    break;
                }
            }
            let start = pos;
            while pos < data.len() && !data[pos].is_ascii_whitespace() {
                pos += 1;
            }
            if start < pos {
                Some(&data[start..pos])
            } else {
                None
            }
        };

        let w_tok = next_token().ok_or("Missing PPM width")?;
        let h_tok = next_token().ok_or("Missing PPM height")?;
        let _max_tok = next_token().ok_or("Missing PPM maxval")?;

        if pos < data.len() && data[pos].is_ascii_whitespace() {
            pos += 1;
        }

        let width: u32 = std::str::from_utf8(w_tok)
            .map_err(|_| "Bad width")?
            .parse()
            .map_err(|_| "Bad width int")?;
        let height: u32 = std::str::from_utf8(h_tok)
            .map_err(|_| "Bad height")?
            .parse()
            .map_err(|_| "Bad height int")?;

        let rgb = &data[pos..];
        let pixel_count = (width as usize).saturating_mul(height as usize);
        let expected_rgb = pixel_count.saturating_mul(3);
        if rgb.len() < expected_rgb {
            return Err("Truncated PPM payload".into());
        }

        let mut rgba = Vec::with_capacity(pixel_count * 4);
        for chunk in rgb[..expected_rgb].chunks_exact(3) {
            rgba.push(chunk[0]);
            rgba.push(chunk[1]);
            rgba.push(chunk[2]);
            rgba.push(255);
        }

        Ok((width, height, rgba))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lopdf::{dictionary, Stream};
    use std::time::Instant;

    fn create_synthetic_pdf(path: &Path, pages: usize) {
        let mut doc = Document::with_version("1.5");
        let pages_id = doc.new_object_id();
        let font_id = doc.add_object(dictionary! {
            "Type" => "Font",
            "Subtype" => "Type1",
            "BaseFont" => "Helvetica",
        });
        let resources_id = doc.add_object(dictionary! {
            "Font" => dictionary! { "F1" => font_id },
        });

        let mut kids = Vec::with_capacity(pages);
        for i in 0..pages {
            let content = format!(
                "BT /F1 18 Tf 72 720 Td (AetherView Page {} NeedleToken) Tj ET\n",
                i + 1
            );
            let content_id = doc.add_object(Stream::new(dictionary! {}, content.into_bytes()));
            let page_id = doc.add_object(dictionary! {
                "Type" => "Page",
                "Parent" => pages_id,
                "Contents" => content_id,
                "Resources" => resources_id,
                "MediaBox" => vec![0.into(), 0.into(), 595.into(), 842.into()],
            });
            kids.push(page_id.into());
        }

        doc.objects.insert(
            pages_id,
            Object::Dictionary(dictionary! {
                "Type" => "Pages",
                "Kids" => kids,
                "Count" => pages as i64,
            }),
        );
        let catalog_id = doc.add_object(dictionary! {
            "Type" => "Catalog",
            "Pages" => pages_id,
        });
        doc.trailer.set("Root", catalog_id);
        doc.save(path).expect("save synthetic pdf");
    }

    #[test]
    fn native_mupdf_renders_white_bg_thumbs_and_searches() {
        let tmp = std::env::temp_dir().join(format!("aether_test_{}.pdf", std::process::id()));
        create_synthetic_pdf(&tmp, 25);

        let doc = PdfDocumentHandle::open(&tmp).expect("open pdf");
        assert_eq!(doc.page_count(), 25);

        let t0 = Instant::now();
        let frame = doc.render_page_surface(0, 108, 0).expect("render page 0");
        let elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;
        assert!(frame.width > 100 && frame.height > 100);
        // White opaque paper background at corner pixel (0, 0)
        assert_eq!(&frame.rgba_pixels[0..4], &[255, 255, 255, 255]);
        println!("PDF page 0 rendered in {:.2} ms via {}", elapsed_ms, doc.active_engine_name);

        let (tw, th, thumb) = doc.render_thumbnail(0, 160).expect("render thumb");
        assert!(tw <= 180 && th <= 320 && !thumb.is_empty());

        let (ftw, fth, fthumb) = PdfDocumentHandle::render_cover_thumbnail_fast(&tmp, 280)
            .expect("fast cover thumb");
        assert!(ftw > 100 && fth > 100 && !fthumb.is_empty());

        if doc.has_native_mupdf() {
            let cancel = CancellationToken::new();
            let hits = doc.search_range(0, 25, "NeedleToken", 50, &cancel);
            assert_eq!(hits.len(), 25);
            let b = hits[0].boxes[0];
            assert!(b[0] >= 0.0 && b[2] <= 1.0 && b[1] >= 0.0 && b[3] <= 1.0);
        }

        let _ = std::fs::remove_file(&tmp);
    }
}
