use aether_core::{AetherError, AetherResult, DecodedFrame};
use bytes::Bytes;
use image::codecs::jpeg::JpegEncoder;
use image::{DynamicImage, ImageFormat, RgbaImage};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::fs::File;
use std::io::BufWriter;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExportFormatChoice {
    Png,
    Jpeg,
    WebP,
    Tiff,
    Qoi,
}

impl ExportFormatChoice {
    pub fn extension(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Jpeg => "jpg",
            Self::WebP => "webp",
            Self::Tiff => "tiff",
            Self::Qoi => "qoi",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Png => "PNG",
            Self::Jpeg => "JPEG",
            Self::WebP => "WebP",
            Self::Tiff => "TIFF",
            Self::Qoi => "QOI",
        }
    }

    /// Returns `true` only when the encoder uses a lossy quality slider (JPEG).
    pub fn uses_lossy_quality(self) -> bool {
        matches!(self, Self::Jpeg)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ResampleFilter {
    Lanczos3,
    CatmullRom,
    Triangle,
    Nearest,
}

impl std::fmt::Display for ResampleFilter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Lanczos3 => write!(f, "Lanczos3"),
            Self::CatmullRom => write!(f, "Bicubic"),
            Self::Triangle => write!(f, "Bilinear"),
            Self::Nearest => write!(f, "Nearest"),
        }
    }
}

impl ResampleFilter {
    pub const ALL: [Self; 4] = [
        Self::Lanczos3,
        Self::CatmullRom,
        Self::Triangle,
        Self::Nearest,
    ];

    pub fn to_image_filter(self) -> image::imageops::FilterType {
        match self {
            Self::Lanczos3 => image::imageops::FilterType::Lanczos3,
            Self::CatmullRom => image::imageops::FilterType::CatmullRom,
            Self::Triangle => image::imageops::FilterType::Triangle,
            Self::Nearest => image::imageops::FilterType::Nearest,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AspectRatioPreset {
    Freeform,
    Square1x1,
    Standard4x3,
    Photo3x2,
    Widescreen16x9,
    Portrait9x16,
    Portrait4x5,
}

impl AspectRatioPreset {
    pub fn label(self) -> &'static str {
        match self {
            Self::Freeform => "Free",
            Self::Square1x1 => "1:1",
            Self::Standard4x3 => "4:3",
            Self::Photo3x2 => "3:2",
            Self::Widescreen16x9 => "16:9",
            Self::Portrait9x16 => "9:16",
            Self::Portrait4x5 => "4:5",
        }
    }

    pub fn ratio(self) -> Option<(u32, u32)> {
        match self {
            Self::Freeform => None,
            Self::Square1x1 => Some((1, 1)),
            Self::Standard4x3 => Some((4, 3)),
            Self::Photo3x2 => Some((3, 2)),
            Self::Widescreen16x9 => Some((16, 9)),
            Self::Portrait9x16 => Some((9, 16)),
            Self::Portrait4x5 => Some((4, 5)),
        }
    }
}

impl std::fmt::Display for AspectRatioPreset {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.label())
    }
}

/// Non-destructive color & tone adjustment layer evaluated in parallel via `rayon`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct ColorAdjustments {
    /// `-100..=100`
    pub brightness: i32,
    /// `-100..=100`
    pub contrast: i32,
    /// `-100..=100`
    pub saturation: i32,
    /// `-100..=100` (cool blue <-> warm amber)
    pub temperature: i32,
    /// `0..=100` (3x3 unsharp mask strength)
    pub sharpen: i32,
    pub grayscale: bool,
    pub invert: bool,
    pub auto_enhance: bool,
}

impl ColorAdjustments {
    pub fn is_identity(&self) -> bool {
        self.brightness == 0
            && self.contrast == 0
            && self.saturation == 0
            && self.temperature == 0
            && self.sharpen == 0
            && !self.grayscale
            && !self.invert
            && !self.auto_enhance
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Applies color adjustments in parallel across all pixels using `rayon`.
    pub fn apply_to_rgba(&self, rgba: &mut [u8], width: u32, height: u32) {
        if self.is_identity() || width == 0 || height == 0 {
            return;
        }

        // Optional 1%–99% histogram auto-levels stretch.
        let (stretch_lo, stretch_scale) = if self.auto_enhance {
            Self::compute_auto_levels(rgba)
        } else {
            (0.0_f32, 1.0_f32)
        };

        let bright_offset = (self.brightness.clamp(-100, 100) as f32) * 1.65;
        let c = self.contrast.clamp(-100, 100) as f32 * 2.55;
        let contrast_factor = (259.0 * (c + 255.0)) / (255.0 * (259.0 - c.min(254.0)));
        let sat_factor = (1.0 + self.saturation.clamp(-100, 100) as f32 / 100.0).max(0.0);
        let temp_shift = (self.temperature.clamp(-100, 100) as f32) * 0.55;
        let do_gray = self.grayscale;
        let do_invert = self.invert;
        let do_stretch = self.auto_enhance;

        rgba.par_chunks_exact_mut(4).for_each(|px| {
            let mut r = px[0] as f32;
            let mut g = px[1] as f32;
            let mut b = px[2] as f32;

            if do_stretch {
                r = (r - stretch_lo) * stretch_scale;
                g = (g - stretch_lo) * stretch_scale;
                b = (b - stretch_lo) * stretch_scale;
            }

            // Brightness + Warmth/Temperature
            r += bright_offset + temp_shift;
            g += bright_offset;
            b += bright_offset - temp_shift;

            // Contrast around mid-gray (128)
            r = (r - 128.0) * contrast_factor + 128.0;
            g = (g - 128.0) * contrast_factor + 128.0;
            b = (b - 128.0) * contrast_factor + 128.0;

            // Saturation / Grayscale using Rec.709 luminance weights
            let luma = 0.2126 * r + 0.7152 * g + 0.0722 * b;
            if do_gray {
                r = luma;
                g = luma;
                b = luma;
            } else if (sat_factor - 1.0).abs() > 0.001 {
                r = luma + (r - luma) * sat_factor;
                g = luma + (g - luma) * sat_factor;
                b = luma + (b - luma) * sat_factor;
            }

            if do_invert {
                r = 255.0 - r;
                g = 255.0 - g;
                b = 255.0 - b;
            }

            px[0] = r.round().clamp(0.0, 255.0) as u8;
            px[1] = g.round().clamp(0.0, 255.0) as u8;
            px[2] = b.round().clamp(0.0, 255.0) as u8;
        });

        // Optional fast 3x3 unsharp-mask pass parallelized by row.
        if self.sharpen > 0 && width >= 3 && height >= 3 {
            let amount = (self.sharpen.clamp(0, 100) as f32) / 50.0;
            let src = rgba.to_vec();
            let stride = (width as usize) * 4;
            let w_usize = width as usize;
            let h_usize = height as usize;

            rgba.par_chunks_exact_mut(stride)
                .enumerate()
                .for_each(|(y, row)| {
                    if y == 0 || y + 1 >= h_usize {
                        return;
                    }
                    let prev_y = (y - 1) * stride;
                    let curr_y = y * stride;
                    let next_y = (y + 1) * stride;

                    for x in 1..(w_usize - 1) {
                        let i = x * 4;
                        for ch in 0..3 {
                            let center = src[curr_y + i + ch] as f32;
                            let blur = (src[prev_y + i + ch] as f32
                                + src[next_y + i + ch] as f32
                                + src[curr_y + i - 4 + ch] as f32
                                + src[curr_y + i + 4 + ch] as f32)
                                * 0.25;
                            let sharpened = center + (center - blur) * amount;
                            row[i + ch] = sharpened.round().clamp(0.0, 255.0) as u8;
                        }
                    }
                });
        }
    }

    fn compute_auto_levels(rgba: &[u8]) -> (f32, f32) {
        let mut hist = [0u64; 256];
        let step = (rgba.len() / 4 / 200_000).max(1);
        let mut count = 0u64;
        for px in rgba.chunks_exact(4).step_by(step) {
            let luma = ((px[0] as u32 * 54 + px[1] as u32 * 183 + px[2] as u32 * 19) >> 8) as usize;
            hist[luma.min(255)] += 1;
            count += 1;
        }
        if count == 0 {
            return (0.0, 1.0);
        }
        let lo_target = count / 100;
        let hi_target = count.saturating_sub(count / 100);
        let mut acc = 0u64;
        let mut lo = 0usize;
        let mut hi = 255usize;
        for (i, &c) in hist.iter().enumerate() {
            acc += c;
            if acc >= lo_target {
                lo = i;
                break;
            }
        }
        acc = 0;
        for (i, &c) in hist.iter().enumerate() {
            acc += c;
            if acc >= hi_target {
                hi = i;
                break;
            }
        }
        let span = (hi.saturating_sub(lo)).max(16) as f32;
        (lo as f32, 255.0 / span)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum EditOperation {
    Rotate90Cw,
    Rotate90Ccw,
    Rotate180,
    FlipHorizontal,
    FlipVertical,
    Crop {
        x: u32,
        y: u32,
        width: u32,
        height: u32,
    },
    Resize {
        width: u32,
        height: u32,
        filter: ResampleFilter,
    },
    Adjustments(ColorAdjustments),
}

impl std::fmt::Display for EditOperation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Rotate90Cw => write!(f, "Rotate 90° CW"),
            Self::Rotate90Ccw => write!(f, "Rotate 90° CCW"),
            Self::Rotate180 => write!(f, "Rotate 180°"),
            Self::FlipHorizontal => write!(f, "Flip Horizontal"),
            Self::FlipVertical => write!(f, "Flip Vertical"),
            Self::Crop {
                x,
                y,
                width,
                height,
            } => write!(f, "Crop ({}×{} at {},{})", width, height, x, y),
            Self::Resize {
                width,
                height,
                filter,
            } => write!(f, "Resize ({}×{} {})", width, height, filter),
            Self::Adjustments(_) => write!(f, "Color Adjustments"),
        }
    }
}

/// Non-destructive operation-based editing pipeline with live adjustment coalescing.
#[derive(Debug, Clone, Default)]
pub struct NonDestructivePipeline {
    committed_ops: Vec<EditOperation>,
    redo_stack: Vec<EditOperation>,
    live_adjustments: ColorAdjustments,
    revision: u64,
}

impl NonDestructivePipeline {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push(&mut self, op: EditOperation) {
        if let EditOperation::Adjustments(adj) = op {
            self.set_adjustments(adj);
            return;
        }
        self.committed_ops.push(op);
        self.redo_stack.clear();
        self.revision += 1;
    }

    /// Updates live adjustments, coalescing consecutive `Adjustments` operations on the undo
    /// stack so slider dragging never floods undo history.
    pub fn set_adjustments(&mut self, adj: ColorAdjustments) {
        if self.live_adjustments == adj {
            return;
        }
        self.live_adjustments = adj;
        if let Some(EditOperation::Adjustments(last)) = self.committed_ops.last_mut() {
            *last = adj;
        } else if !adj.is_identity() {
            self.committed_ops.push(EditOperation::Adjustments(adj));
        }
        self.redo_stack.clear();
        self.revision += 1;
    }

    pub fn adjustments(&self) -> ColorAdjustments {
        self.live_adjustments
    }

    pub fn reset_adjustments(&mut self) {
        self.live_adjustments.reset();
        self.committed_ops
            .retain(|op| !matches!(op, EditOperation::Adjustments(_)));
        self.redo_stack.clear();
        self.revision += 1;
    }

    pub fn undo(&mut self) -> bool {
        if let Some(op) = self.committed_ops.pop() {
            self.redo_stack.push(op);
            self.sync_live_adjustments_from_stack();
            self.revision += 1;
            true
        } else {
            false
        }
    }

    pub fn redo(&mut self) -> bool {
        if let Some(op) = self.redo_stack.pop() {
            self.committed_ops.push(op);
            self.sync_live_adjustments_from_stack();
            self.revision += 1;
            true
        } else {
            false
        }
    }

    fn sync_live_adjustments_from_stack(&mut self) {
        self.live_adjustments = self
            .committed_ops
            .iter()
            .rev()
            .find_map(|op| match op {
                EditOperation::Adjustments(a) => Some(*a),
                _ => None,
            })
            .unwrap_or_default();
    }

    pub fn reset(&mut self) {
        self.committed_ops.clear();
        self.redo_stack.clear();
        self.live_adjustments.reset();
        self.revision += 1;
    }

    pub fn can_undo(&self) -> bool {
        !self.committed_ops.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    pub fn is_modified(&self) -> bool {
        !self.committed_ops.is_empty() || !self.live_adjustments.is_identity()
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn operations(&self) -> &[EditOperation] {
        &self.committed_ops
    }

    /// Evaluates geometric transforms first and applies the latest color adjustment layer once
    /// in parallel via `rayon`.
    pub fn evaluate(&self, base: &DecodedFrame) -> AetherResult<DecodedFrame> {
        self.evaluate_with_optional_crop(base, None)
    }

    /// Evaluates committed geometric transforms, an optional non-destructive preview crop
    /// (for previewing pending crops inside Adjust/Export tabs without committing), and then
    /// the live `rayon`-accelerated color adjustments.
    pub fn evaluate_with_optional_crop(
        &self,
        base: &DecodedFrame,
        preview_crop: Option<(u32, u32, u32, u32)>,
    ) -> AetherResult<DecodedFrame> {
        if !self.is_modified() && preview_crop.is_none() {
            return Ok(base.clone());
        }

        let has_geom = preview_crop.is_some()
            || self
                .committed_ops
                .iter()
                .any(|op| !matches!(op, EditOperation::Adjustments(_)));

        let (width, height, mut raw_rgba) = if has_geom {
            let rgba = RgbaImage::from_raw(base.width, base.height, base.rgba_pixels.to_vec())
                .ok_or_else(|| AetherError::DecodeError("Invalid base RGBA buffer".into()))?;
            let mut img = DynamicImage::ImageRgba8(rgba);
            for op in &self.committed_ops {
                if !matches!(op, EditOperation::Adjustments(_)) {
                    img = Self::apply_geometric(img, op);
                }
            }
            if let Some((x, y, width, height)) = preview_crop {
                img = Self::apply_geometric(
                    img,
                    &EditOperation::Crop {
                        x,
                        y,
                        width,
                        height,
                    },
                );
            }
            let out = img.to_rgba8();
            let (w, h) = out.dimensions();
            (w, h, out.into_raw())
        } else {
            (base.width, base.height, base.rgba_pixels.to_vec())
        };

        if !self.live_adjustments.is_identity() {
            self.live_adjustments
                .apply_to_rgba(&mut raw_rgba, width, height);
        }

        let mut metadata = base.metadata.clone();
        metadata.width = width;
        metadata.height = height;

        Ok(DecodedFrame {
            width,
            height,
            rgba_pixels: Bytes::from(raw_rgba),
            metadata,
            is_preview: base.is_preview,
        })
    }

    /// Evaluates only geometric ops (without color adjustments) to quickly know output dimensions.
    pub fn geometric_dimensions(&self, base_w: u32, base_h: u32) -> (u32, u32) {
        let mut w = base_w.max(1);
        let mut h = base_h.max(1);
        for op in &self.committed_ops {
            match op {
                EditOperation::Rotate90Cw | EditOperation::Rotate90Ccw => {
                    std::mem::swap(&mut w, &mut h);
                }
                EditOperation::Crop { width, height, .. } => {
                    w = (*width).clamp(1, w);
                    h = (*height).clamp(1, h);
                }
                EditOperation::Resize { width, height, .. } => {
                    w = (*width).clamp(1, 32768);
                    h = (*height).clamp(1, 32768);
                }
                _ => {}
            }
        }
        (w, h)
    }

    fn apply_geometric(img: DynamicImage, op: &EditOperation) -> DynamicImage {
        match op {
            EditOperation::Rotate90Cw => img.rotate90(),
            EditOperation::Rotate90Ccw => img.rotate270(),
            EditOperation::Rotate180 => img.rotate180(),
            EditOperation::FlipHorizontal => img.fliph(),
            EditOperation::FlipVertical => img.flipv(),
            EditOperation::Crop {
                x,
                y,
                width,
                height,
            } => {
                let max_w = img.width();
                let max_h = img.height();
                let cx = (*x).min(max_w.saturating_sub(1));
                let cy = (*y).min(max_h.saturating_sub(1));
                let cw = (*width).clamp(1, max_w.saturating_sub(cx));
                let ch = (*height).clamp(1, max_h.saturating_sub(cy));
                img.crop_imm(cx, cy, cw, ch)
            }
            EditOperation::Resize {
                width,
                height,
                filter,
            } => {
                let nw = (*width).clamp(1, 32768);
                let nh = (*height).clamp(1, 32768);
                img.resize_exact(nw, nh, filter.to_image_filter())
            }
            EditOperation::Adjustments(_) => img,
        }
    }

    pub fn export_frame(
        frame: &DecodedFrame,
        target_path: &Path,
        jpeg_quality: u8,
    ) -> AetherResult<()> {
        let rgba = RgbaImage::from_raw(frame.width, frame.height, frame.rgba_pixels.to_vec())
            .ok_or_else(|| AetherError::DecodeError("Invalid RGBA buffer for export".into()))?;

        let ext = target_path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase())
            .unwrap_or_else(|| "png".into());

        match ext.as_str() {
            "jpg" | "jpeg" => {
                let file = File::create(target_path).map_err(|source| AetherError::Io {
                    path: target_path.to_path_buf(),
                    source,
                })?;
                let writer = BufWriter::new(file);
                let rgb = DynamicImage::ImageRgba8(rgba).to_rgb8();
                let mut encoder = JpegEncoder::new_with_quality(writer, jpeg_quality.clamp(1, 100));
                encoder
                    .encode_image(&rgb)
                    .map_err(|e| AetherError::DecodeError(e.to_string()))?;
            }
            "webp" => {
                rgba.save_with_format(target_path, ImageFormat::WebP)
                    .map_err(|e| AetherError::DecodeError(e.to_string()))?;
            }
            "tif" | "tiff" => {
                rgba.save_with_format(target_path, ImageFormat::Tiff)
                    .map_err(|e| AetherError::DecodeError(e.to_string()))?;
            }
            "bmp" => {
                rgba.save_with_format(target_path, ImageFormat::Bmp)
                    .map_err(|e| AetherError::DecodeError(e.to_string()))?;
            }
            "qoi" => {
                rgba.save_with_format(target_path, ImageFormat::Qoi)
                    .map_err(|e| AetherError::DecodeError(e.to_string()))?;
            }
            _ => {
                rgba.save_with_format(target_path, ImageFormat::Png)
                    .map_err(|e| AetherError::DecodeError(e.to_string()))?;
            }
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aether_core::{ColorSpaceInfo, ExifSummary, ImageMetadata};
    use std::path::PathBuf;

    fn sample_frame(w: u32, h: u32) -> DecodedFrame {
        let mut rgba = Vec::with_capacity((w * h * 4) as usize);
        for y in 0..h {
            for x in 0..w {
                rgba.push(((x * 255) / w.max(1)) as u8);
                rgba.push(((y * 255) / h.max(1)) as u8);
                rgba.push(128);
                rgba.push(255);
            }
        }
        DecodedFrame {
            width: w,
            height: h,
            rgba_pixels: Bytes::from(rgba),
            metadata: ImageMetadata {
                path: PathBuf::from("test.png"),
                file_name: "test.png".into(),
                file_size_bytes: 0,
                width: w,
                height: h,
                format_name: "PNG".into(),
                bit_depth: 8,
                has_alpha: true,
                is_animated: false,
                color_space: ColorSpaceInfo::Srgb,
                icc_profile_present: false,
                exif: ExifSummary::default(),
            },
            is_preview: false,
        }
    }

    #[test]
    fn pipeline_crop_rotate_and_undo_redo() {
        let base = sample_frame(100, 50);
        let mut pipe = NonDestructivePipeline::new();
        pipe.push(EditOperation::Rotate90Cw);
        let out = pipe.evaluate(&base).unwrap();
        assert_eq!((out.width, out.height), (50, 100));

        pipe.push(EditOperation::Crop {
            x: 10,
            y: 10,
            width: 30,
            height: 40,
        });
        let cropped = pipe.evaluate(&base).unwrap();
        assert_eq!((cropped.width, cropped.height), (30, 40));

        assert!(pipe.undo());
        let undone = pipe.evaluate(&base).unwrap();
        assert_eq!((undone.width, undone.height), (50, 100));

        assert!(pipe.redo());
        let redone = pipe.evaluate(&base).unwrap();
        assert_eq!((redone.width, redone.height), (30, 40));
    }

    #[test]
    fn adjustments_coalesce_and_transform_pixels() {
        let base = sample_frame(32, 32);
        let mut pipe = NonDestructivePipeline::new();

        let mut adj = ColorAdjustments::default();
        adj.brightness = 20;
        pipe.set_adjustments(adj);
        adj.invert = true;
        adj.grayscale = true;
        adj.sharpen = 35;
        adj.auto_enhance = true;
        pipe.set_adjustments(adj);

        assert_eq!(pipe.operations().len(), 1);
        let out = pipe.evaluate(&base).unwrap();
        assert_ne!(out.rgba_pixels, base.rgba_pixels);
        // Grayscale invariant: R == G == B for every pixel
        for px in out.rgba_pixels.chunks_exact(4) {
            assert_eq!(px[0], px[1]);
            assert_eq!(px[1], px[2]);
            assert_eq!(px[3], 255);
        }

        assert_eq!(AspectRatioPreset::Widescreen16x9.ratio(), Some((16, 9)));
        assert!(ExportFormatChoice::Jpeg.uses_lossy_quality());
        assert!(!ExportFormatChoice::Png.uses_lossy_quality());
    }

    #[test]
    fn evaluate_with_optional_crop_is_non_destructive() {
        let base = sample_frame(100, 80);
        let mut pipe = NonDestructivePipeline::new();
        let mut adj = ColorAdjustments::default();
        adj.brightness = 15;
        pipe.set_adjustments(adj);

        let preview = pipe
            .evaluate_with_optional_crop(&base, Some((10, 10, 40, 30)))
            .unwrap();
        assert_eq!((preview.width, preview.height), (40, 30));

        // Base pipeline still evaluates full uncropped frame.
        let full = pipe.evaluate(&base).unwrap();
        assert_eq!((full.width, full.height), (100, 80));
    }
}
