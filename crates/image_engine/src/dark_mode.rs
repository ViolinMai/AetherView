//! Smart Light-to-Dark Mode Converter for Novels, PDFs, and Manga Pages.
//!
//! Direct high-performance Rust port of the user's `DARKMODEupdate.py` pipeline:
//! - Smart Invert via precomputed LUTs: maps white paper (`255`) to comfortable dark gray
//!   (`dark_bg = [18, 18, 18]`) and black ink (`0`) to soft light text (`light_text = [224, 224, 224]`).
//! - Heuristic Illustration Detection: runs at a compact downsampled resolution (`<= 512px`)
//!   with separable Gaussian blur, Sobel hysteresis edge detection (30/150), separable
//!   rectangular dilation, 4-connected region bounding boxes, area filtering (`>= 0.115%` of
//!   page area, matching `10_000 px` at ~300 DPI), and mid-tone ratio check (`50..=200 > 0.08`).
//!   Detected illustrations are kept in their original colors dimmed by `illustration_dim` (`0.85`).

use std::collections::VecDeque;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DarkModeConfig {
    pub dark_bg: [u8; 3],
    pub light_text: [u8; 3],
    pub preserve_illustrations: bool,
    pub illustration_dim: f32,
    pub mid_tone_threshold: f32,
}

impl Default for DarkModeConfig {
    fn default() -> Self {
        Self {
            dark_bg: [18, 18, 18],
            light_text: [224, 224, 224],
            preserve_illustrations: true,
            illustration_dim: 0.85,
            mid_tone_threshold: 0.08,
        }
    }
}

/// Applies the smart dark-mode transformation in place on an RGBA8 pixel buffer.
/// Alpha values are preserved unchanged.
pub fn apply_novel_dark_mode_rgba(
    rgba: &mut [u8],
    width: u32,
    height: u32,
    cfg: &DarkModeConfig,
) {
    let w = width as usize;
    let h = height as usize;
    if w == 0 || h == 0 || rgba.len() < w * h * 4 {
        return;
    }

    // Precompute LUTs so pixel transforms run in a tight branch-free loop.
    let mut invert_lut = [[0u8; 256]; 3];
    for c in 0..3 {
        let bg = cfg.dark_bg[c] as f32;
        let fg = cfg.light_text[c] as f32;
        let span = fg - bg;
        for v in 0..256 {
            let inv = 1.0 - (v as f32 / 255.0);
            invert_lut[c][v] = (bg + inv * span).round().clamp(0.0, 255.0) as u8;
        }
    }

    let dim_factor = cfg.illustration_dim.clamp(0.1, 1.0);
    let mut dim_lut = [0u8; 256];
    for v in 0..256 {
        dim_lut[v] = (v as f32 * dim_factor).round().clamp(0.0, 255.0) as u8;
    }

    let preserve_rects = if cfg.preserve_illustrations && width >= 64 && height >= 64 {
        detect_illustration_rects(rgba, width, height, cfg.mid_tone_threshold)
    } else {
        Vec::new()
    };

    if preserve_rects.is_empty() {
        for px in rgba[..w * h * 4].chunks_exact_mut(4) {
            px[0] = invert_lut[0][px[0] as usize];
            px[1] = invert_lut[1][px[1] as usize];
            px[2] = invert_lut[2][px[2] as usize];
        }
        return;
    }

    // Apply row-by-row using a tiny per-row mask so we never clone the full RGBA frame.
    let mut row_preserve = vec![false; w];
    for y in 0..h {
        row_preserve.fill(false);
        let y_u = y as u32;
        let mut any_in_row = false;
        for &(x0, y0, x1, y1) in &preserve_rects {
            if y_u >= y0 && y_u <= y1 {
                let s = (x0 as usize).min(w);
                let e = (x1 as usize + 1).min(w);
                if s < e {
                    row_preserve[s..e].fill(true);
                    any_in_row = true;
                }
            }
        }
        let row_start = y * w * 4;
        let row_slice = &mut rgba[row_start..row_start + w * 4];
        if any_in_row {
            for (x, px) in row_slice.chunks_exact_mut(4).enumerate() {
                if row_preserve[x] {
                    px[0] = dim_lut[px[0] as usize];
                    px[1] = dim_lut[px[1] as usize];
                    px[2] = dim_lut[px[2] as usize];
                } else {
                    px[0] = invert_lut[0][px[0] as usize];
                    px[1] = invert_lut[1][px[1] as usize];
                    px[2] = invert_lut[2][px[2] as usize];
                }
            }
        } else {
            for px in row_slice.chunks_exact_mut(4) {
                px[0] = invert_lut[0][px[0] as usize];
                px[1] = invert_lut[1][px[1] as usize];
                px[2] = invert_lut[2][px[2] as usize];
            }
        }
    }
}

/// Detects illustration bounding boxes `(x0, y0, x1, y1)` in full image coordinates.
fn detect_illustration_rects(
    rgba: &[u8],
    width: u32,
    height: u32,
    mid_tone_threshold: f32,
) -> Vec<(u32, u32, u32, u32)> {
    let max_dim = 512.0_f32;
    let scale = (max_dim / width.max(height) as f32).min(1.0);
    let dw = ((width as f32 * scale).round() as usize).max(16);
    let dh = ((height as f32 * scale).round() as usize).max(16);
    let w_usize = width as usize;
    let h_usize = height as usize;

    // 1. Downsample to grayscale luminance (Rec. 601)
    let mut gray = vec![0u8; dw * dh];
    for dy in 0..dh {
        let sy = ((dy * h_usize) / dh).min(h_usize - 1);
        let src_row = sy * w_usize * 4;
        for dx in 0..dw {
            let sx = ((dx * w_usize) / dw).min(w_usize - 1);
            let i = src_row + sx * 4;
            let luma = (77u32 * rgba[i] as u32
                + 150u32 * rgba[i + 1] as u32
                + 29u32 * rgba[i + 2] as u32)
                >> 8;
            gray[dy * dw + dx] = luma as u8;
        }
    }

    // 2. Separable 5-tap Gaussian blur ([1, 4, 6, 4, 1] / 16)
    let mut blur_h = vec![0u8; dw * dh];
    for y in 0..dh {
        let row = y * dw;
        for x in 0..dw {
            let xm2 = x.saturating_sub(2);
            let xm1 = x.saturating_sub(1);
            let xp1 = (x + 1).min(dw - 1);
            let xp2 = (x + 2).min(dw - 1);
            let acc = gray[row + xm2] as u32
                + 4 * gray[row + xm1] as u32
                + 6 * gray[row + x] as u32
                + 4 * gray[row + xp1] as u32
                + gray[row + xp2] as u32;
            blur_h[row + x] = (acc >> 4) as u8;
        }
    }
    let mut blurred = vec![0u8; dw * dh];
    for y in 0..dh {
        let ym2 = y.saturating_sub(2) * dw;
        let ym1 = y.saturating_sub(1) * dw;
        let yc = y * dw;
        let yp1 = (y + 1).min(dh - 1) * dw;
        let yp2 = (y + 2).min(dh - 1) * dw;
        for x in 0..dw {
            let acc = blur_h[ym2 + x] as u32
                + 4 * blur_h[ym1 + x] as u32
                + 6 * blur_h[yc + x] as u32
                + 4 * blur_h[yp1 + x] as u32
                + blur_h[yp2 + x] as u32;
            blurred[yc + x] = (acc >> 4) as u8;
        }
    }

    // 3. Sobel gradient magnitude + Canny-style dual-threshold hysteresis (30 / 150)
    let mut edges = vec![0u8; dw * dh]; // 0 = none, 1 = weak, 2 = strong
    let mut queue = VecDeque::new();
    for y in 1..dh.saturating_sub(1) {
        for x in 1..dw.saturating_sub(1) {
            let p00 = blurred[(y - 1) * dw + (x - 1)] as i32;
            let p01 = blurred[(y - 1) * dw + x] as i32;
            let p02 = blurred[(y - 1) * dw + (x + 1)] as i32;
            let p10 = blurred[y * dw + (x - 1)] as i32;
            let p12 = blurred[y * dw + (x + 1)] as i32;
            let p20 = blurred[(y + 1) * dw + (x - 1)] as i32;
            let p21 = blurred[(y + 1) * dw + x] as i32;
            let p22 = blurred[(y + 1) * dw + (x + 1)] as i32;

            let gx = -p00 + p02 - 2 * p10 + 2 * p12 - p20 + p22;
            let gy = -p00 - 2 * p01 - p02 + p20 + 2 * p21 + p22;
            let mag = gx.abs() + gy.abs();
            let idx = y * dw + x;
            if mag >= 150 {
                edges[idx] = 2;
                queue.push_back((x, y));
            } else if mag >= 30 {
                edges[idx] = 1;
            }
        }
    }
    while let Some((cx, cy)) = queue.pop_front() {
        let x0 = cx.saturating_sub(1);
        let x1 = (cx + 1).min(dw - 1);
        let y0 = cy.saturating_sub(1);
        let y1 = (cy + 1).min(dh - 1);
        for ny in y0..=y1 {
            for nx in x0..=x1 {
                let nidx = ny * dw + nx;
                if edges[nidx] == 1 {
                    edges[nidx] = 2;
                    queue.push_back((nx, ny));
                }
            }
        }
    }

    // 4. Separable rectangular dilation matching 20x20 kernel x 4 iterations at 300 DPI.
    let rad = ((dw as f32 * 0.016).round() as usize).clamp(4, 20);
    let mut dil_h = vec![false; dw * dh];
    for y in 0..dh {
        let row = y * dw;
        let mut count = 0usize;
        for x in 0..rad.min(dw) {
            if edges[row + x] == 2 {
                count += 1;
            }
        }
        for x in 0..dw {
            if x + rad < dw && edges[row + x + rad] == 2 {
                count += 1;
            }
            if x > rad && edges[row + x - rad - 1] == 2 {
                count = count.saturating_sub(1);
            }
            dil_h[row + x] = count > 0;
        }
    }
    let mut dilated = vec![false; dw * dh];
    for x in 0..dw {
        let mut count = 0usize;
        for y in 0..rad.min(dh) {
            if dil_h[y * dw + x] {
                count += 1;
            }
        }
        for y in 0..dh {
            if y + rad < dh && dil_h[(y + rad) * dw + x] {
                count += 1;
            }
            if y > rad && dil_h[(y - rad - 1) * dw + x] {
                count = count.saturating_sub(1);
            }
            dilated[y * dw + x] = count > 0;
        }
    }

    // 5. 4-connected BFS bounding boxes + area & mid-tone ratio filter.
    let min_area = ((dw * dh) as f32 * 0.00115).max(16.0);
    let mut visited = vec![false; dw * dh];
    let mut rects = Vec::new();
    let sx_scale = width as f32 / dw as f32;
    let sy_scale = height as f32 / dh as f32;

    for y in 0..dh {
        for x in 0..dw {
            let start = y * dw + x;
            if !dilated[start] || visited[start] {
                continue;
            }
            visited[start] = true;
            queue.clear();
            queue.push_back((x, y));
            let (mut min_x, mut max_x, mut min_y, mut max_y) = (x, x, y, y);

            while let Some((cx, cy)) = queue.pop_front() {
                if cx < min_x {
                    min_x = cx;
                }
                if cx > max_x {
                    max_x = cx;
                }
                if cy < min_y {
                    min_y = cy;
                }
                if cy > max_y {
                    max_y = cy;
                }

                if cx > 0 {
                    let ni = cy * dw + (cx - 1);
                    if dilated[ni] && !visited[ni] {
                        visited[ni] = true;
                        queue.push_back((cx - 1, cy));
                    }
                }
                if cx + 1 < dw {
                    let ni = cy * dw + (cx + 1);
                    if dilated[ni] && !visited[ni] {
                        visited[ni] = true;
                        queue.push_back((cx + 1, cy));
                    }
                }
                if cy > 0 {
                    let ni = (cy - 1) * dw + cx;
                    if dilated[ni] && !visited[ni] {
                        visited[ni] = true;
                        queue.push_back((cx, cy - 1));
                    }
                }
                if cy + 1 < dh {
                    let ni = (cy + 1) * dw + cx;
                    if dilated[ni] && !visited[ni] {
                        visited[ni] = true;
                        queue.push_back((cx, cy + 1));
                    }
                }
            }

            let bw = max_x - min_x + 1;
            let bh = max_y - min_y + 1;
            let box_area = (bw * bh) as f32;
            if box_area < min_area {
                continue;
            }

            let mut mid_tones = 0usize;
            for ry in min_y..=max_y {
                let row = ry * dw;
                for rx in min_x..=max_x {
                    let g = gray[row + rx];
                    if (50..=200).contains(&g) {
                        mid_tones += 1;
                    }
                }
            }
            let ratio = mid_tones as f32 / box_area;
            if ratio > mid_tone_threshold {
                let fx0 = (min_x as f32 * sx_scale).floor().max(0.0) as u32;
                let fy0 = (min_y as f32 * sy_scale).floor().max(0.0) as u32;
                let fx1 = (((max_x + 1) as f32 * sx_scale).ceil() as u32).min(width - 1);
                let fy1 = (((max_y + 1) as f32 * sy_scale).ceil() as u32).min(height - 1);
                rects.push((fx0, fy0, fx1, fy1));
            }
        }
    }

    rects
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn smart_invert_maps_white_and_black_accurately() {
        let mut buf = vec![
            255, 255, 255, 255, // pure white -> 18,18,18
            0, 0, 0, 200, // pure black -> 224,224,224 (alpha preserved)
        ];
        apply_novel_dark_mode_rgba(&mut buf, 2, 1, &DarkModeConfig::default());
        assert_eq!(&buf[0..4], &[18, 18, 18, 255]);
        assert_eq!(&buf[4..8], &[224, 224, 224, 200]);
    }

    #[test]
    fn preserves_and_dims_large_midtone_illustration() {
        let w = 240u32;
        let h = 320u32;
        let mut buf = vec![255u8; (w * h * 4) as usize];
        // Draw a shaded illustration block in the middle with mid-tone gradient + border
        for y in 80..200 {
            for x in 40..200 {
                let idx = ((y * w + x) * 4) as usize;
                let val = if x == 40 || x == 199 || y == 80 || y == 199 {
                    15
                } else {
                    (90 + ((x - 40) % 90)) as u8
                };
                buf[idx] = val;
                buf[idx + 1] = (val as u16 * 3 / 4) as u8;
                buf[idx + 2] = (val.saturating_add(20)).min(220);
                buf[idx + 3] = 255;
            }
        }
        let sample_bg_before = ((10 * w + 10) * 4) as usize;
        let sample_art_before = ((140 * w + 120) * 4) as usize;
        let orig_r = buf[sample_art_before];
        let orig_g = buf[sample_art_before + 1];
        let orig_b = buf[sample_art_before + 2];

        apply_novel_dark_mode_rgba(&mut buf, w, h, &DarkModeConfig::default());

        // White paper corner smart-inverted to dark gray [18,18,18]
        assert_eq!(&buf[sample_bg_before..sample_bg_before + 3], &[18, 18, 18]);

        // Illustration pixel kept original hue dimmed to ~0.85x (NOT inverted!)
        let exp_r = (orig_r as f32 * 0.85).round() as i32;
        let exp_g = (orig_g as f32 * 0.85).round() as i32;
        let exp_b = (orig_b as f32 * 0.85).round() as i32;
        assert!((buf[sample_art_before] as i32 - exp_r).abs() <= 2);
        assert!((buf[sample_art_before + 1] as i32 - exp_g).abs() <= 2);
        assert!((buf[sample_art_before + 2] as i32 - exp_b).abs() <= 2);
    }
}
