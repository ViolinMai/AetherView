use aether_core::{natural_cmp, AetherError, AetherResult, DecodedFrame};
use aether_image::{FormatRegistry, ImageCacheSystem, ImageEngine};
use bytes::Bytes;
use image::DynamicImage;
use lru::LruCache;
use parking_lot::{Mutex, RwLock};
use std::collections::BTreeMap;
use std::fs::File;
use std::io::{BufReader, Read};
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use zip::ZipArchive;

/// Maximum uncompressed page size allowed from a CBZ entry (128 MB) to guard against ZIP bombs.
const MAX_ENTRY_UNCOMPRESSED_BYTES: u64 = 128 * 1024 * 1024;
/// Maximum compression ratio allowed before flagging a suspicious archive entry.
/// Solid white/black manga covers legitimately compress > 150:1, so allow up to 1000:1.
const MAX_COMPRESSION_RATIO: u64 = 1000;
/// Number of persistent ZipArchive readers kept open to eliminate central-directory re-parsing.
const ARCHIVE_POOL_SIZE: usize = 3;

#[derive(Debug, Clone)]
pub struct CbzPageEntry {
    pub archive_index: usize,
    pub display_name: String,
    pub uncompressed_size: u64,
}

struct CbzArchivePool {
    path: PathBuf,
    slots: Vec<Mutex<Option<ZipArchive<BufReader<File>>>>>,
    next_slot: AtomicUsize,
}

impl CbzArchivePool {
    fn new(path: PathBuf, initial: ZipArchive<BufReader<File>>) -> Self {
        let mut slots = Vec::with_capacity(ARCHIVE_POOL_SIZE);
        slots.push(Mutex::new(Some(initial)));
        for _ in 1..ARCHIVE_POOL_SIZE {
            slots.push(Mutex::new(None));
        }
        Self {
            path,
            slots,
            next_slot: AtomicUsize::new(0),
        }
    }

    fn read_entry_bytes(&self, archive_index: usize, cap_hint: usize) -> AetherResult<Vec<u8>> {
        let start = self.next_slot.fetch_add(1, Ordering::Relaxed) % self.slots.len();

        // Try acquiring an uncontended slot first to keep parallel page decodes lock-free.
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
            let file = File::open(&self.path).map_err(|source| AetherError::Io {
                path: self.path.clone(),
                source,
            })?;
            let reader = BufReader::with_capacity(64 * 1024, file);
            let archive = ZipArchive::new(reader)
                .map_err(|e| AetherError::ArchiveError(format!("Invalid CBZ/ZIP archive: {}", e)))?;
            *guard = Some(archive);
        }

        let archive = guard.as_mut().expect("archive slot initialized");
        let zip_file = archive
            .by_index(archive_index)
            .map_err(|e| AetherError::ArchiveError(e.to_string()))?;

        let cap = cap_hint.min(MAX_ENTRY_UNCOMPRESSED_BYTES as usize);
        let mut buf = Vec::with_capacity(cap);
        zip_file
            .take(MAX_ENTRY_UNCOMPRESSED_BYTES)
            .read_to_end(&mut buf)
            .map_err(|e| AetherError::ArchiveError(e.to_string()))?;

        Ok(buf)
    }
}

#[derive(Clone)]
pub struct CbzDocument {
    pub archive_path: PathBuf,
    pub pages: Vec<CbzPageEntry>,
    pub default_aspect: f32,
    aspect_overrides: Arc<RwLock<BTreeMap<usize, f32>>>,
    pool: Arc<CbzArchivePool>,
    thumb_cache: Arc<Mutex<LruCache<usize, (u32, u32, Bytes)>>>,
}

impl CbzDocument {
    /// Opens a CBZ archive without extracting to disk, keeps a persistent pooled `ZipArchive`
    /// handle so page reads never re-parse the central directory, validates paths against traversal,
    /// filters supported images, and sorts pages naturally (1.jpg, 2.jpg, 10.jpg).
    pub fn open(path: &Path) -> AetherResult<Self> {
        let file = File::open(path).map_err(|source| AetherError::Io {
            path: path.to_path_buf(),
            source,
        })?;
        let reader = BufReader::with_capacity(64 * 1024, file);
        let mut archive = ZipArchive::new(reader)
            .map_err(|e| AetherError::ArchiveError(format!("Invalid CBZ/ZIP archive: {}", e)))?;

        let mut pages = Vec::with_capacity(archive.len());

        for idx in 0..archive.len() {
            let entry = archive
                .by_index(idx)
                .map_err(|e| AetherError::ArchiveError(e.to_string()))?;

            if entry.is_dir() {
                continue;
            }

            // Security: Reject path traversal attempts (`..` or leading `/`)
            let Some(enclosed_path) = entry.enclosed_name() else {
                continue;
            };

            if !FormatRegistry::is_supported_image_extension(&enclosed_path) {
                continue;
            }

            let uncompressed = entry.size();
            let compressed = entry.compressed_size().max(1);

            if uncompressed > MAX_ENTRY_UNCOMPRESSED_BYTES {
                return Err(AetherError::ArchiveError(format!(
                    "Archive entry '{}' exceeds safety limit ({} bytes)",
                    enclosed_path.display(),
                    uncompressed
                )));
            }

            if uncompressed / compressed > MAX_COMPRESSION_RATIO {
                return Err(AetherError::ArchiveError(format!(
                    "Suspicious compression ratio on entry '{}' (potential ZIP bomb)",
                    enclosed_path.display()
                )));
            }

            pages.push(CbzPageEntry {
                archive_index: idx,
                display_name: enclosed_path.to_string_lossy().to_string(),
                uncompressed_size: uncompressed,
            });
        }

        pages.sort_by(|a, b| natural_cmp(&a.display_name, &b.display_name));

        if pages.is_empty() {
            return Err(AetherError::ArchiveError(
                "CBZ archive contains no supported comic page images".into(),
            ));
        }

        // Probe first page header dimensions for accurate initial virtual layout aspect ratio.
        let mut default_aspect = 0.7;
        if let Some(first) = pages.first() {
            if let Ok(mut entry) = archive.by_index(first.archive_index) {
                let mut probe = Vec::with_capacity(first.uncompressed_size.min(512 * 1024) as usize);
                if entry.by_ref().take(512 * 1024).read_to_end(&mut probe).is_ok() {
                    if let Ok(reader) = image::ImageReader::new(std::io::Cursor::new(&probe))
                        .with_guessed_format()
                    {
                        if let Ok((w, h)) = reader.into_dimensions() {
                            if w > 0 && h > 0 {
                                default_aspect = (w as f32 / h as f32).clamp(0.08, 12.0);
                            }
                        }
                    }
                }
            }
        }

        let thumb_cap = NonZeroUsize::new(128).expect("non-zero thumb cache");

        Ok(Self {
            archive_path: path.to_path_buf(),
            pages,
            default_aspect,
            aspect_overrides: Arc::new(RwLock::new(BTreeMap::new())),
            pool: Arc::new(CbzArchivePool::new(path.to_path_buf(), archive)),
            thumb_cache: Arc::new(Mutex::new(LruCache::new(thumb_cap))),
        })
    }

    pub fn page_count(&self) -> usize {
        self.pages.len()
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

    fn record_aspect(&self, page_index: usize, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }
        let aspect = (width as f32 / height as f32).clamp(0.08, 12.0);
        if (aspect - self.default_aspect).abs() > 0.015 {
            self.aspect_overrides.write().insert(page_index, aspect);
        }
    }

    /// Returns raw encoded image bytes for a page directly from the pooled `ZipArchive`
    /// without decoding/re-encoding (ideal for fast LAN streaming).
    pub fn read_raw_page_bytes(&self, page_number: usize) -> AetherResult<(String, Vec<u8>)> {
        let entry_meta = self.pages.get(page_number).ok_or_else(|| {
            AetherError::ArchiveError(format!("Page index {} out of bounds", page_number))
        })?;
        let buf = self
            .pool
            .read_entry_bytes(entry_meta.archive_index, entry_meta.uncompressed_size as usize)?;
        Ok((entry_meta.display_name.clone(), buf))
    }

    /// Reads and decodes a single comic page directly from the pooled persistent `ZipArchive`
    /// into a zero-copy `Bytes` RGBA buffer.
    pub fn decode_page(&self, page_number: usize, engine: &ImageEngine) -> AetherResult<DecodedFrame> {
        let entry_meta = self.pages.get(page_number).ok_or_else(|| {
            AetherError::ArchiveError(format!("Page index {} out of bounds", page_number))
        })?;

        let buf = self
            .pool
            .read_entry_bytes(entry_meta.archive_index, entry_meta.uncompressed_size as usize)?;

        let virtual_path = self.archive_path.join(&entry_meta.display_name);
        let frame = engine.decode_bytes(&buf, &virtual_path)?;
        self.record_aspect(page_number, frame.width, frame.height);
        Ok(frame)
    }

    /// Decodes a compact sidebar thumbnail (~160px wide) and caches it in a bounded 128-entry LRU.
    pub fn decode_thumbnail(
        &self,
        page_number: usize,
        max_width_px: u32,
        engine: &ImageEngine,
    ) -> AetherResult<(u32, u32, Bytes)> {
        if let Some(hit) = self.thumb_cache.lock().get(&page_number).cloned() {
            return Ok(hit);
        }

        let frame = self.decode_page(page_number, engine)?;
        let target = max_width_px.clamp(64, 320);
        let src = image::RgbaImage::from_raw(frame.width, frame.height, frame.rgba_pixels.to_vec())
            .ok_or_else(|| AetherError::ArchiveError("Invalid CBZ RGBA buffer".into()))?;
        let thumb = DynamicImage::ImageRgba8(src)
            .thumbnail(target, target * 2)
            .to_rgba8();
        let (tw, th) = thumb.dimensions();
        let res = (tw, th, Bytes::from(thumb.into_raw()));
        self.thumb_cache.lock().put(page_number, res.clone());
        Ok(res)
    }

    /// Fast, disk-cached cover thumbnail decoder for library grids.
    /// Checks the disk thumbnail cache first, and on a miss reads ONLY the naturally-first
    /// supported image entry inside the CBZ without probing or keeping an archive pool open.
    pub fn decode_cover_thumbnail(
        path: &Path,
        max_width_px: u32,
        engine: &ImageEngine,
    ) -> AetherResult<(u32, u32, Bytes)> {
        let target = max_width_px.clamp(64, 480);
        let cache_key = ImageCacheSystem::compute_file_key(path);
        if let Some(hit) = engine.cache.get_or_load_disk_thumbnail(&cache_key, target) {
            return Ok(hit);
        }

        let file = File::open(path).map_err(|source| AetherError::Io {
            path: path.to_path_buf(),
            source,
        })?;
        let reader = BufReader::with_capacity(64 * 1024, file);
        let mut archive = ZipArchive::new(reader)
            .map_err(|e| AetherError::ArchiveError(format!("Invalid CBZ/ZIP archive: {}", e)))?;

        let mut candidates: Vec<(usize, String, u64)> = Vec::new();
        for idx in 0..archive.len() {
            let entry = archive
                .by_index(idx)
                .map_err(|e| AetherError::ArchiveError(e.to_string()))?;
            if entry.is_dir() {
                continue;
            }
            let Some(enclosed_path) = entry.enclosed_name() else {
                continue;
            };
            if !FormatRegistry::is_supported_image_extension(&enclosed_path) {
                continue;
            }
            let uncompressed = entry.size();
            let compressed = entry.compressed_size().max(1);
            if uncompressed > MAX_ENTRY_UNCOMPRESSED_BYTES
                || uncompressed / compressed > MAX_COMPRESSION_RATIO
            {
                continue;
            }
            let name = enclosed_path.to_string_lossy().to_string();
            candidates.push((idx, name, uncompressed));
        }

        candidates.sort_by(|a, b| natural_cmp(&a.1, &b.1));
        if candidates.is_empty() {
            return Err(AetherError::ArchiveError(
                "CBZ archive contains no supported comic page images".into(),
            ));
        }

        let _ = engine;
        let mut last_err = String::from("No decodable cover image in CBZ");
        for (cand_idx, cand_name, cand_size) in candidates.into_iter().take(3) {
            let Ok(zip_file) = archive.by_index(cand_idx) else {
                continue;
            };
            let mut buf =
                Vec::with_capacity((cand_size as usize).min(MAX_ENTRY_UNCOMPRESSED_BYTES as usize));
            if zip_file
                .take(MAX_ENTRY_UNCOMPRESSED_BYTES)
                .read_to_end(&mut buf)
                .is_err()
            {
                continue;
            }
            match image::load_from_memory(&buf) {
                Ok(dyn_img) => {
                    let thumb = dyn_img
                        .resize(target, target * 2, image::imageops::FilterType::Triangle)
                        .to_rgba8();
                    let (tw, th) = thumb.dimensions();
                    let raw = Bytes::from(thumb.into_raw());
                    engine
                        .cache
                        .store_disk_thumbnail(&cache_key, target, tw, th, &raw);
                    return Ok((tw, th, raw));
                }
                Err(e) => {
                    last_err = format!("Failed decoding CBZ cover '{}': {}", cand_name, e);
                }
            }
        }
        Err(AetherError::ArchiveError(last_err))
    }
}
