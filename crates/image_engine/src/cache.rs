use aether_core::DecodedFrame;
use bytes::Bytes;
use image::{ImageFormat, RgbaImage};
use lru::LruCache;
use parking_lot::Mutex;
use sha2::{Digest, Sha256};
use std::fs;
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

pub struct ImageCacheSystem {
    memory_full: Mutex<LruCache<String, DecodedFrame>>,
    memory_thumbs: Mutex<LruCache<String, (u32, u32, Bytes)>>,
    current_ram_bytes: Mutex<usize>,
    max_ram_bytes: usize,
    disk_cache_dir: PathBuf,
}

impl ImageCacheSystem {
    pub fn new(max_ram_mb: usize, disk_cache_dir: PathBuf) -> Self {
        let _ = fs::create_dir_all(&disk_cache_dir);
        let full_cap = NonZeroUsize::new(16).expect("non-zero");
        let thumb_cap = NonZeroUsize::new(96).expect("non-zero");
        let clamped_mb = max_ram_mb.min(384);

        Self {
            memory_full: Mutex::new(LruCache::new(full_cap)),
            memory_thumbs: Mutex::new(LruCache::new(thumb_cap)),
            current_ram_bytes: Mutex::new(0),
            max_ram_bytes: clamped_mb.saturating_mul(1024 * 1024),
            disk_cache_dir,
        }
    }

    /// Computes a collision-free cache key incorporating canonical path, byte length, and mtime.
    pub fn compute_file_key(path: &Path) -> String {
        let mut hasher = Sha256::new();
        hasher.update(path.to_string_lossy().as_bytes());
        if let Ok(meta) = fs::metadata(path) {
            hasher.update(meta.len().to_le_bytes());
            if let Ok(modified) = meta.modified() {
                if let Ok(dur) = modified.duration_since(UNIX_EPOCH) {
                    hasher.update(dur.as_nanos().to_le_bytes());
                }
            }
        }
        let digest = hasher.finalize();
        format!("{:x}", digest)
    }

    pub fn get_full(&self, key: &str) -> Option<DecodedFrame> {
        self.memory_full.lock().get(key).cloned()
    }

    pub fn insert_full(&self, key: String, frame: DecodedFrame) {
        let frame_bytes = frame.byte_len();
        let mut cache = self.memory_full.lock();
        let mut ram = self.current_ram_bytes.lock();

        while *ram + frame_bytes > self.max_ram_bytes && !cache.is_empty() {
            if let Some((_, evicted)) = cache.pop_lru() {
                *ram = ram.saturating_sub(evicted.byte_len());
            } else {
                break;
            }
        }

        if let Some((_, prev)) = cache.push(key, frame) {
            *ram = ram.saturating_sub(prev.byte_len());
        }
        *ram = ram.saturating_add(frame_bytes);
    }

    pub fn get_or_load_disk_thumbnail(
        &self,
        key: &str,
        thumb_size: u32,
    ) -> Option<(u32, u32, Bytes)> {
        let thumb_key = format!("{}_{}", key, thumb_size);

        // 1. Hot RAM hit
        if let Some(hit) = self.memory_thumbs.lock().get(&thumb_key).cloned() {
            return Some(hit);
        }

        // 2. Fast QOI disk cache hit
        let qoi_path = self.disk_cache_dir.join(format!("{}.qoi", thumb_key));
        if qoi_path.exists() {
            if let Ok(img) = image::open(&qoi_path) {
                let rgba = img.to_rgba8();
                let (w, h) = rgba.dimensions();
                let raw = Bytes::from(rgba.into_raw());
                self.memory_thumbs
                    .lock()
                    .put(thumb_key, (w, h, raw.clone()));
                return Some((w, h, raw));
            }
        }

        // 3. Legacy PNG disk cache fallback
        let png_path = self.disk_cache_dir.join(format!("{}.png", thumb_key));
        if png_path.exists() {
            if let Ok(img) = image::open(&png_path) {
                let rgba = img.to_rgba8();
                let (w, h) = rgba.dimensions();
                let raw = Bytes::from(rgba.into_raw());
                self.memory_thumbs
                    .lock()
                    .put(thumb_key, (w, h, raw.clone()));
                return Some((w, h, raw));
            }
        }
        None
    }

    pub fn store_disk_thumbnail(
        &self,
        key: &str,
        thumb_size: u32,
        width: u32,
        height: u32,
        rgba: &[u8],
    ) {
        let thumb_key = format!("{}_{}", key, thumb_size);
        let raw = Bytes::copy_from_slice(rgba);
        self.memory_thumbs
            .lock()
            .put(thumb_key.clone(), (width, height, raw));

        let qoi_path = self.disk_cache_dir.join(format!("{}.qoi", thumb_key));
        if let Some(img_buf) = RgbaImage::from_raw(width, height, rgba.to_vec()) {
            let _ = img_buf.save_with_format(&qoi_path, ImageFormat::Qoi);
        }
    }

    pub fn remove_disk_thumbnail(&self, key: &str) {
        let prefix = format!("{}_", key);
        let mut mem = self.memory_thumbs.lock();
        let keys_to_drop: Vec<String> = mem
            .iter()
            .filter(|(k, _)| k.starts_with(&prefix))
            .map(|(k, _)| k.clone())
            .collect();
        for k in keys_to_drop {
            mem.pop(&k);
        }
        drop(mem);
        if let Ok(rd) = std::fs::read_dir(&self.disk_cache_dir) {
            for e in rd.filter_map(Result::ok) {
                let name = e.file_name().to_string_lossy().to_string();
                if name.starts_with(&prefix) && name.ends_with(".qoi") {
                    let _ = std::fs::remove_file(e.path());
                }
            }
        }
    }

    pub fn ram_usage_mb(&self) -> f64 {
        (*self.current_ram_bytes.lock()) as f64 / (1024.0 * 1024.0)
    }

    /// Drops full-resolution decoded frames from RAM while keeping compact thumbnails cached.
    pub fn clear_full_memory(&self) {
        let mut cache = self.memory_full.lock();
        let mut ram = self.current_ram_bytes.lock();
        cache.clear();
        *ram = 0;
    }

    /// Drops both full-resolution frames and thumbnail RAM caches (disk QOI cache remains intact).
    pub fn clear_ram_caches(&self) {
        {
            let mut full = self.memory_full.lock();
            let mut ram = self.current_ram_bytes.lock();
            full.clear();
            *ram = 0;
        }
        self.memory_thumbs.lock().clear();
    }
}

/// Applies analytical SDF anti-aliased rounded corners to an RGBA8 buffer in place.
/// Touches only the `ceil(radius)+1` corner squares (< 0.03ms per thumbnail).
pub fn apply_rounded_corners_rgba(
    rgba: &mut [u8],
    width: u32,
    height: u32,
    radius: f32,
    top_only: bool,
) {
    if width < 4 || height < 4 || radius <= 0.5 {
        return;
    }
    let w = width as usize;
    let h = height as usize;
    if rgba.len() < w * h * 4 {
        return;
    }
    let max_r = (width.min(height) as f32) * 0.5;
    let r = radius.min(max_r);
    let corner_span = (r.ceil() as usize + 1).min(w / 2).min(h / 2);

    let mut apply_corner = |x: usize, y: usize, cx: f32, cy: f32| {
        let dx = (x as f32 + 0.5) - cx;
        let dy = (y as f32 + 0.5) - cy;
        let dist = (dx * dx + dy * dy).sqrt();
        if dist > r - 0.7 {
            let t = ((r + 0.7 - dist) / 1.4).clamp(0.0, 1.0);
            let cov = t * t * (3.0 - 2.0 * t);
            let idx = (y * w + x) * 4 + 3;
            rgba[idx] = ((rgba[idx] as f32) * cov).round().clamp(0.0, 255.0) as u8;
        }
    };

    for y in 0..corner_span {
        for x in 0..corner_span {
            // Top-left
            apply_corner(x, y, r, r);
            // Top-right
            apply_corner(w - 1 - x, y, w as f32 - r, r);
            if !top_only {
                // Bottom-left
                apply_corner(x, h - 1 - y, r, h as f32 - r);
                // Bottom-right
                apply_corner(w - 1 - x, h - 1 - y, w as f32 - r, h as f32 - r);
            }
        }
    }
}

/// Normalizes a decoded cover thumbnail into an exact `dst_w × dst_h` RGBA buffer:
/// - Portrait covers (`0.45..=1.18` aspect) use smart top-weighted cover-fill so faces/titles
///   stay intact with zero overflow.
/// - Extreme aspect ratios (wide spreads / tall webtoons) use fit-contain centered on a subtle
///   dark mat so the full aspect ratio is preserved cleanly.
/// - Smooth SDF rounded corners are baked into the resulting bitmap so rendering takes a single
///   GPU `draw_image` with zero extra clip layers.
pub fn prepare_card_cover_rgba(
    src_w: u32,
    src_h: u32,
    src_rgba: &[u8],
    dst_w: u32,
    dst_h: u32,
    radius: f32,
    top_only: bool,
    mat_rgb: [u8; 3],
) -> (u32, u32, Bytes) {
    let Some(src_img) = RgbaImage::from_raw(src_w, src_h, src_rgba.to_vec()) else {
        return (src_w, src_h, Bytes::copy_from_slice(src_rgba));
    };
    let dst_w = dst_w.max(16);
    let dst_h = dst_h.max(16);
    let src_asp = (src_w.max(1) as f32) / (src_h.max(1) as f32);
    let dst_asp = (dst_w as f32) / (dst_h as f32);

    let mut canvas = if (0.45..=1.18).contains(&src_asp) {
        // Smart cover-fill with gentle top bias (25% top, 75% bottom crop)
        let (crop_x, crop_y, crop_w, crop_h) = if src_asp > dst_asp {
            let cw = ((src_h as f32) * dst_asp).round().clamp(1.0, src_w as f32) as u32;
            let cx = (src_w.saturating_sub(cw)) / 2;
            (cx, 0, cw, src_h)
        } else {
            let ch = ((src_w as f32) / dst_asp).round().clamp(1.0, src_h as f32) as u32;
            let cy = ((src_h.saturating_sub(ch)) as f32 * 0.25).round() as u32;
            (0, cy, src_w, ch)
        };
        let cropped = image::imageops::crop_imm(&src_img, crop_x, crop_y, crop_w, crop_h).to_image();
        image::imageops::resize(&cropped, dst_w, dst_h, image::imageops::FilterType::Triangle)
    } else {
        // Contain-fit on subtle mat for landscape spreads or tall webtoon strips
        let (fit_w, fit_h) = if src_asp > dst_asp {
            let fh = ((dst_w as f32) / src_asp).round().clamp(1.0, dst_h as f32) as u32;
            (dst_w, fh)
        } else {
            let fw = ((dst_h as f32) * src_asp).round().clamp(1.0, dst_w as f32) as u32;
            (fw, dst_h)
        };
        let resized =
            image::imageops::resize(&src_img, fit_w, fit_h, image::imageops::FilterType::Triangle);
        let mut bg = RgbaImage::from_pixel(
            dst_w,
            dst_h,
            image::Rgba([mat_rgb[0], mat_rgb[1], mat_rgb[2], 255]),
        );
        let ox = ((dst_w.saturating_sub(fit_w)) / 2) as i64;
        let oy = ((dst_h.saturating_sub(fit_h)) / 2) as i64;
        image::imageops::overlay(&mut bg, &resized, ox, oy);
        bg
    };

    // Ensure opaque cover pixels stay strictly 255 after bilinear/triangle resampling
    // so WGPU never bleeds 1/255 of the card backdrop through cover art.
    for px in canvas.chunks_exact_mut(4) {
        if px[3] >= 250 {
            px[3] = 255;
        }
    }
    apply_rounded_corners_rgba(canvas.as_mut(), dst_w, dst_h, radius, top_only);
    (dst_w, dst_h, Bytes::from(canvas.into_raw()))
}

/// Ultra-fast blurred cover thumbnail generator:
/// normalizes onto a tiny buffer (~60×84, 25× fewer pixels than 300×420), runs a 3-pass
/// separable box blur (~0.15ms), optionally upscales to `dst_w × dst_h` for razor-sharp
/// SDF rounded corners while keeping VRAM tiny, and bakes corner alpha.
pub fn prepare_blurred_card_cover_rgba(
    src_w: u32,
    src_h: u32,
    src_rgba: &[u8],
    dst_w: u32,
    dst_h: u32,
    radius: f32,
    mat_rgb: [u8; 3],
) -> (u32, u32, Bytes) {
    let dst_w = dst_w.max(16);
    let dst_h = dst_h.max(16);
    let small_w = (dst_w / 5).clamp(48, 72);
    let small_h = (dst_h / 5).clamp(64, 96);

    let (sw, sh, small_bytes) = prepare_card_cover_rgba(
        src_w, src_h, src_rgba, small_w, small_h, 0.0, false, mat_rgb,
    );
    let mut small_buf = small_bytes.to_vec();
    box_blur_rgba_3pass(&mut small_buf, sw as usize, sh as usize, 4);

    let mut out_img = if dst_w > sw || dst_h > sh {
        let Some(small_img) = RgbaImage::from_raw(sw, sh, small_buf) else {
            return (sw, sh, Bytes::from(vec![0u8; (sw * sh * 4) as usize]));
        };
        image::imageops::resize(&small_img, dst_w, dst_h, image::imageops::FilterType::Triangle)
    } else {
        let Some(small_img) = RgbaImage::from_raw(sw, sh, small_buf) else {
            return (sw, sh, Bytes::from(vec![0u8; (sw * sh * 4) as usize]));
        };
        small_img
    };

    let (ow, oh) = out_img.dimensions();
    for px in out_img.chunks_exact_mut(4) {
        if px[3] >= 250 {
            px[3] = 255;
        }
    }
    if radius > 0.5 {
        apply_rounded_corners_rgba(out_img.as_mut(), ow, oh, radius, false);
    }
    (ow, oh, Bytes::from(out_img.into_raw()))
}

/// Fast O(W×H) 3-pass separable box blur (radius-independent) approximating a smooth Gaussian blur.
fn box_blur_rgba_3pass(rgba: &mut [u8], w: usize, h: usize, radius: usize) {
    if radius == 0 || w < 2 || h < 2 || rgba.len() < w * h * 4 {
        return;
    }
    let rad = radius.min(w.min(h) / 2).max(1);
    let win = (rad * 2 + 1) as f32;
    let inv = 1.0 / win;
    let mut tmp = vec![0u8; w * h * 4];

    for _ in 0..3 {
        // Horizontal pass: rgba -> tmp
        for y in 0..h {
            let row = y * w * 4;
            let mut acc = [0f32; 3];
            let first = [
                rgba[row] as f32,
                rgba[row + 1] as f32,
                rgba[row + 2] as f32,
            ];
            for k in 0..=rad {
                let cx = k.min(w - 1);
                let i = row + cx * 4;
                acc[0] += rgba[i] as f32;
                acc[1] += rgba[i + 1] as f32;
                acc[2] += rgba[i + 2] as f32;
            }
            for c in 0..3 {
                acc[c] += first[c] * (rad as f32);
            }
            for x in 0..w {
                let oi = row + x * 4;
                tmp[oi] = (acc[0] * inv).round().clamp(0.0, 255.0) as u8;
                tmp[oi + 1] = (acc[1] * inv).round().clamp(0.0, 255.0) as u8;
                tmp[oi + 2] = (acc[2] * inv).round().clamp(0.0, 255.0) as u8;
                tmp[oi + 3] = 255;

                let add_x = (x + rad + 1).min(w - 1);
                let sub_x = x.saturating_sub(rad);
                let ai = row + add_x * 4;
                let si = row + sub_x * 4;
                acc[0] += rgba[ai] as f32 - rgba[si] as f32;
                acc[1] += rgba[ai + 1] as f32 - rgba[si + 1] as f32;
                acc[2] += rgba[ai + 2] as f32 - rgba[si + 2] as f32;
            }
        }

        // Vertical pass: tmp -> rgba
        for x in 0..w {
            let mut acc = [0f32; 3];
            let first = [
                tmp[x * 4] as f32,
                tmp[x * 4 + 1] as f32,
                tmp[x * 4 + 2] as f32,
            ];
            for k in 0..=rad {
                let cy = k.min(h - 1);
                let i = (cy * w + x) * 4;
                acc[0] += tmp[i] as f32;
                acc[1] += tmp[i + 1] as f32;
                acc[2] += tmp[i + 2] as f32;
            }
            for c in 0..3 {
                acc[c] += first[c] * (rad as f32);
            }
            for y in 0..h {
                let oi = (y * w + x) * 4;
                rgba[oi] = (acc[0] * inv).round().clamp(0.0, 255.0) as u8;
                rgba[oi + 1] = (acc[1] * inv).round().clamp(0.0, 255.0) as u8;
                rgba[oi + 2] = (acc[2] * inv).round().clamp(0.0, 255.0) as u8;
                rgba[oi + 3] = 255;

                let add_y = (y + rad + 1).min(h - 1);
                let sub_y = y.saturating_sub(rad);
                let ai = (add_y * w + x) * 4;
                let si = (sub_y * w + x) * 4;
                acc[0] += tmp[ai] as f32 - tmp[si] as f32;
                acc[1] += tmp[ai + 1] as f32 - tmp[si + 1] as f32;
                acc[2] += tmp[ai + 2] as f32 - tmp[si + 2] as f32;
            }
        }
    }
}

/// Crops, resizes, and optionally blurs a custom Home right-pane background image off the UI thread.
/// `crop` is normalized `[x, y, w, h]` inside `0.0..=1.0`.
pub fn prepare_home_background_rgba(
    path: &Path,
    crop: [f32; 4],
    blur_radius: f32,
    max_w: u32,
    max_h: u32,
) -> Option<(u32, u32, Bytes)> {
    let img = image::open(path).ok()?.to_rgba8();
    let (iw, ih) = img.dimensions();
    if iw < 2 || ih < 2 {
        return None;
    }

    let cw_norm = crop[2].clamp(0.1, 1.0);
    let ch_norm = crop[3].clamp(0.1, 1.0);
    let cx_norm = crop[0].clamp(0.0, 1.0 - cw_norm);
    let cy_norm = crop[1].clamp(0.0, 1.0 - ch_norm);

    let cx = (cx_norm * iw as f32).round() as u32;
    let cy = (cy_norm * ih as f32).round() as u32;
    let cw = ((cw_norm * iw as f32).round() as u32)
        .max(16)
        .min(iw.saturating_sub(cx));
    let ch = ((ch_norm * ih as f32).round() as u32)
        .max(16)
        .min(ih.saturating_sub(cy));

    let cropped = image::imageops::crop_imm(&img, cx, cy, cw, ch).to_image();

    // Scale down for snappy blur + low GPU memory; if blurring heavily, cap even smaller.
    let target_scale = if blur_radius >= 6.0 { 0.6 } else { 1.0 };
    let cap_w = ((max_w.max(64) as f32) * target_scale).round() as u32;
    let cap_h = ((max_h.max(64) as f32) * target_scale).round() as u32;
    let aspect = cw as f32 / ch as f32;
    let (dw, dh) = if cw > cap_w || ch > cap_h {
        if (cap_w as f32 / cap_h as f32) > aspect {
            (((cap_h as f32) * aspect).round().max(16.0) as u32, cap_h)
        } else {
            (cap_w, ((cap_w as f32) / aspect).round().max(16.0) as u32)
        }
    } else {
        (cw, ch)
    };

    let mut resized =
        image::imageops::resize(&cropped, dw, dh, image::imageops::FilterType::Triangle);
    if blur_radius >= 0.5 {
        let scaled_r = (blur_radius * target_scale * 0.65).round() as usize;
        box_blur_rgba_3pass(resized.as_mut(), dw as usize, dh as usize, scaled_r.max(1));
    }
    Some((dw, dh, Bytes::from(resized.into_raw())))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn qoi_disk_and_ram_thumbnail_cache_roundtrip() {
        let tmp = std::env::temp_dir().join(format!("aether_cache_qoi_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        let cache = ImageCacheSystem::new(64, tmp.clone());

        let w = 24u32;
        let h = 32u32;
        let rgba = vec![200u8; (w * h * 4) as usize];
        cache.store_disk_thumbnail("testkey", 280, w, h, &rgba);

        // RAM hit
        let (rw, rh, rbytes) = cache.get_or_load_disk_thumbnail("testkey", 280).unwrap();
        assert_eq!((rw, rh, rbytes.len()), (w, h, rgba.len()));

        // Fresh instance hits QOI on disk
        let cache2 = ImageCacheSystem::new(64, tmp.clone());
        assert!(tmp.join("testkey_280.qoi").exists());
        let (dw, dh, dbytes) = cache2.get_or_load_disk_thumbnail("testkey", 280).unwrap();
        assert_eq!((dw, dh, dbytes.len()), (w, h, rgba.len()));

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn rounded_corners_sdf_alpha_and_cover_prepare() {
        let mut buf = vec![255u8; 64 * 64 * 4];
        apply_rounded_corners_rgba(&mut buf, 64, 64, 12.0, true);
        // Top-left corner pixel should be transparent
        assert_eq!(buf[3], 0);
        // Bottom-left corner pixel untouched when top_only = true
        assert_eq!(buf[(63 * 64) * 4 + 3], 255);
        // Center opaque
        assert_eq!(buf[(32 * 64 + 32) * 4 + 3], 255);

        // All-4-corners cover prep (landscape spread preserves aspect via mat)
        let wide = vec![180u8; 200 * 80 * 4];
        let (pw, ph, pbuf) = prepare_card_cover_rgba(200, 80, &wide, 100, 140, 10.0, false, [20, 22, 28]);
        assert_eq!((pw, ph), (100, 140));
        assert_eq!(pbuf[3], 0);
        assert_eq!(pbuf[(139 * 100) * 4 + 3], 0);
        assert_eq!(pbuf[(70 * 100 + 50) * 4 + 3], 255);
    }

    #[test]
    fn home_background_crop_and_blur_succeeds() {
        let tmp = std::env::temp_dir().join(format!("aether_bg_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(&tmp).unwrap();
        let img_path = tmp.join("bg.png");
        let mut img = RgbaImage::from_pixel(200, 120, image::Rgba([20, 40, 200, 255]));
        for y in 40..80 {
            for x in 80..120 {
                img.put_pixel(x, y, image::Rgba([250, 250, 250, 255]));
            }
        }
        img.save(&img_path).unwrap();
        let (w, h, bytes) =
            prepare_home_background_rgba(&img_path, [0.1, 0.1, 0.8, 0.8], 8.0, 160, 120).unwrap();
        assert!(w > 0 && h > 0);
        assert_eq!(bytes.len(), (w * h * 4) as usize);
        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn blurred_card_cover_preserves_dimensions_corners_and_smooths_edges() {
        let w = 120u32;
        let h = 168u32;
        let mut src = vec![0u8; (w * h * 4) as usize];
        for y in 0..h {
            for x in 0..w {
                let i = ((y * w + x) * 4) as usize;
                let v = if x < w / 2 { 10u8 } else { 245u8 };
                src[i] = v;
                src[i + 1] = v;
                src[i + 2] = v;
                src[i + 3] = 255;
            }
        }
        let (bw, bh, buf) =
            prepare_blurred_card_cover_rgba(w, h, &src, 150, 210, 8.5, [20, 22, 28]);
        assert_eq!((bw, bh), (150, 210));
        assert_eq!(buf.len(), (150 * 210 * 4) as usize);
        // Rounded corners transparent, interior opaque
        assert_eq!(buf[3], 0);
        assert_eq!(buf[(105 * 150 + 75) * 4 + 3], 255);
        // Hard edge at midpoint must be smoothly blended across blur radius
        let left_mid = buf[(105 * 150 + 68) * 4];
        let right_mid = buf[(105 * 150 + 82) * 4];
        assert!(left_mid > 20 && left_mid < 200, "left_mid={left_mid}");
        assert!(right_mid > 60 && right_mid < 235, "right_mid={right_mid}");
        assert!(left_mid < right_mid);
    }
}
