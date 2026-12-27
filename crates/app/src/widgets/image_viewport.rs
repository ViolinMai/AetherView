use crate::app::messages::Message;
use aether_core::ZoomMode;
use aether_editing::AspectRatioPreset;
use aether_ocr::{OcrTextBlock, TextBoundingBox};
use iced::advanced::image::Renderer as ImageRenderer;
use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer::{self, Quad};
use iced::advanced::widget::{self, Widget};
use iced::advanced::{Clipboard, Shell};
use iced::keyboard::{key::Named, Key, Modifiers};
use iced::mouse::{self, Button, Cursor, ScrollDelta};
use iced::widget::image::Handle as ImageHandle;
use iced::{Background, Border, Color, Element, Event, Length, Point, Rectangle, Size};
use std::collections::HashSet;
use std::time::Instant;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum CropDragHandle {
    #[default]
    None,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
    TopEdge,
    BottomEdge,
    LeftEdge,
    RightEdge,
    MoveInside,
    NewSelection,
}

#[derive(Default)]
struct ViewportInteractionState {
    is_panning: bool,
    drag_start_cursor: Point,
    drag_start_pan: (f32, f32),
    active_crop_handle: CropDragHandle,
    crop_start_cursor_px: (i32, i32),
    crop_start_rect: (i32, i32, i32, i32),
    last_click_instant: Option<Instant>,
    last_top_hover: bool,
    ocr_selecting: bool,
    ocr_drag_start: Point,
    ocr_drag_current: Point,
}

/// Pure placement math separated for unit testing of strict in-frame zoom/pan invariants.
#[derive(Debug, Clone, Copy)]
pub struct ImagePlacement {
    pub effective_scale: f32,
    pub fit_scale: f32,
    pub clamped_pan_x: f32,
    pub clamped_pan_y: f32,
    pub max_pan_x: f32,
    pub max_pan_y: f32,
    pub img_rect: Rectangle,
}

pub fn compute_image_placement(
    bounds: Rectangle,
    img_width: u32,
    img_height: u32,
    zoom_mode: ZoomMode,
    zoom_scale: f32,
    pan_x: f32,
    pan_y: f32,
    crop_enabled: bool,
) -> ImagePlacement {
    let vw = bounds.width.max(1.0);
    let vh = bounds.height.max(1.0);
    let iw = img_width.max(1) as f32;
    let ih = img_height.max(1) as f32;

    let margin = if crop_enabled { 40.0 } else { 0.0 };
    let fit_scale = ((vw - margin).max(16.0) / iw)
        .min((vh - margin).max(16.0) / ih)
        .clamp(0.01, 32.0);

    let effective_scale = match zoom_mode {
        ZoomMode::FitWindow => fit_scale,
        ZoomMode::FitWidth => ((vw - margin).max(16.0) / iw).clamp(0.01, 32.0),
        ZoomMode::FitHeight => ((vh - margin).max(16.0) / ih).clamp(0.01, 32.0),
        ZoomMode::ActualSize => 1.0,
        ZoomMode::Custom => zoom_scale.clamp(fit_scale, 32.0),
    };

    let drawn_w = iw * effective_scale;
    let drawn_h = ih * effective_scale;

    let max_pan_x = ((drawn_w - vw) * 0.5).max(0.0);
    let max_pan_y = ((drawn_h - vh) * 0.5).max(0.0);

    let clamped_pan_x = pan_x.clamp(-max_pan_x, max_pan_x);
    let clamped_pan_y = pan_y.clamp(-max_pan_y, max_pan_y);

    let img_x = bounds.x + (vw - drawn_w) * 0.5 + clamped_pan_x;
    let img_y = bounds.y + (vh - drawn_h) * 0.5 + clamped_pan_y;

    ImagePlacement {
        effective_scale,
        fit_scale,
        clamped_pan_x,
        clamped_pan_y,
        max_pan_x,
        max_pan_y,
        img_rect: Rectangle {
            x: img_x,
            y: img_y,
            width: drawn_w,
            height: drawn_h,
        },
    }
}

pub fn compute_wheel_zoom(
    bounds: Rectangle,
    img_width: u32,
    img_height: u32,
    placement: ImagePlacement,
    cursor_pos: Point,
    lines: f32,
) -> (f32, f32, f32, bool) {
    let step = lines.clamp(-3.0, 3.0);
    let factor = 1.14_f32.powf(step);
    let next_scale = (placement.effective_scale * factor).clamp(placement.fit_scale, 32.0);

    if step < 0.0 && next_scale <= placement.fit_scale * 1.004 {
        return (placement.fit_scale, 0.0, 0.0, true);
    }

    let center_x = bounds.x + bounds.width * 0.5;
    let center_y = bounds.y + bounds.height * 0.5;
    let rel_cx = cursor_pos.x - center_x;
    let rel_cy = cursor_pos.y - center_y;

    let next_drawn_w = (img_width.max(1) as f32) * next_scale;
    let next_drawn_h = (img_height.max(1) as f32) * next_scale;
    let next_max_x = ((next_drawn_w - bounds.width) * 0.5).max(0.0);
    let next_max_y = ((next_drawn_h - bounds.height) * 0.5).max(0.0);

    let scale_ratio = next_scale / placement.effective_scale.max(0.0001);
    let cursor_x = (placement.clamped_pan_x - rel_cx) * scale_ratio + rel_cx;
    let cursor_y = (placement.clamped_pan_y - rel_cy) * scale_ratio + rel_cy;

    let (next_pan_x, next_pan_y) = if step < 0.0 {
        let prop_x = if placement.max_pan_x > 0.5 {
            placement.clamped_pan_x * (next_max_x / placement.max_pan_x)
        } else {
            0.0
        };
        let prop_y = if placement.max_pan_y > 0.5 {
            placement.clamped_pan_y * (next_max_y / placement.max_pan_y)
        } else {
            0.0
        };
        (
            (cursor_x * 0.5 + prop_x * 0.5).clamp(-next_max_x, next_max_x),
            (cursor_y * 0.5 + prop_y * 0.5).clamp(-next_max_y, next_max_y),
        )
    } else {
        (
            cursor_x.clamp(-next_max_x, next_max_x),
            cursor_y.clamp(-next_max_y, next_max_y),
        )
    };

    (next_scale, next_pan_x, next_pan_y, false)
}

/// Computes exact non-overlapping scrim rectangles covering `bounds \ union(cutouts)` using
/// a Y-band sweep so dimmed OCR spotlight regions never double-darken where cutouts sit nearby.
pub fn compute_scrim_rects(bounds: Rectangle, cutouts: &[Rectangle]) -> Vec<Rectangle> {
    let bx0 = bounds.x;
    let by0 = bounds.y;
    let bx1 = bounds.x + bounds.width;
    let by1 = bounds.y + bounds.height;

    if bx1 <= bx0 || by1 <= by0 {
        return Vec::new();
    }

    let mut clipped: Vec<(f32, f32, f32, f32)> = Vec::new();
    for r in cutouts {
        let x0 = r.x.max(bx0);
        let y0 = r.y.max(by0);
        let x1 = (r.x + r.width).min(bx1);
        let y1 = (r.y + r.height).min(by1);
        if x1 > x0 + 0.1 && y1 > y0 + 0.1 {
            clipped.push((x0, y0, x1, y1));
        }
    }

    if clipped.is_empty() {
        return vec![bounds];
    }

    let mut ys: Vec<f32> = Vec::with_capacity(clipped.len() * 2 + 2);
    ys.push(by0);
    ys.push(by1);
    for &(_, y0, _, y1) in &clipped {
        ys.push(y0);
        ys.push(y1);
    }
    ys.sort_by(f32::total_cmp);
    ys.dedup_by(|a, b| (*a - *b).abs() < 0.05);

    let mut scrims = Vec::new();
    for pair in ys.windows(2) {
        let band_y0 = pair[0];
        let band_y1 = pair[1];
        if band_y1 - band_y0 < 0.1 {
            continue;
        }
        let mid_y = (band_y0 + band_y1) * 0.5;

        let mut active_x: Vec<(f32, f32)> = clipped
            .iter()
            .filter(|&&(_, y0, _, y1)| y0 <= mid_y && mid_y <= y1)
            .map(|&(x0, _, x1, _)| (x0, x1))
            .collect();

        if active_x.is_empty() {
            scrims.push(Rectangle::new(
                Point::new(bx0, band_y0),
                Size::new(bx1 - bx0, band_y1 - band_y0),
            ));
            continue;
        }

        active_x.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut cursor_x = bx0;
        for (cx0, cx1) in active_x {
            if cx0 > cursor_x + 0.1 {
                scrims.push(Rectangle::new(
                    Point::new(cursor_x, band_y0),
                    Size::new(cx0 - cursor_x, band_y1 - band_y0),
                ));
            }
            if cx1 > cursor_x {
                cursor_x = cx1;
            }
        }
        if bx1 > cursor_x + 0.1 {
            scrims.push(Rectangle::new(
                Point::new(cursor_x, band_y0),
                Size::new(bx1 - cursor_x, band_y1 - band_y0),
            ));
        }
    }

    scrims
}

fn norm_box_to_screen(b: &TextBoundingBox, img_rect: Rectangle) -> Rectangle {
    Rectangle::new(
        Point::new(
            img_rect.x + b.norm_x * img_rect.width,
            img_rect.y + b.norm_y * img_rect.height,
        ),
        Size::new(
            (b.norm_w * img_rect.width).max(2.0),
            (b.norm_h * img_rect.height).max(2.0),
        ),
    )
}

fn pad_rect_inside(r: Rectangle, pad_x: f32, pad_y: f32, outer: Rectangle) -> Rectangle {
    let x0 = (r.x - pad_x).max(outer.x);
    let y0 = (r.y - pad_y).max(outer.y);
    let x1 = (r.x + r.width + pad_x).min(outer.x + outer.width);
    let y1 = (r.y + r.height + pad_y).min(outer.y + outer.height);
    Rectangle::new(
        Point::new(x0, y0),
        Size::new((x1 - x0).max(1.0), (y1 - y0).max(1.0)),
    )
}

fn rect_intersects(a: Rectangle, b: Rectangle) -> bool {
    a.x < b.x + b.width && a.x + a.width > b.x && a.y < b.y + b.height && a.y + a.height > b.y
}

pub struct InteractiveViewport<'a> {
    pub primary_handle: Option<ImageHandle>,
    pub img_width: u32,
    pub img_height: u32,
    pub zoom_mode: ZoomMode,
    pub zoom_scale: f32,
    pub pan_x: f32,
    pub pan_y: f32,
    pub is_fullscreen: bool,
    pub bg_color: Color,
    pub accent_color: Color,
    pub crop_enabled: bool,
    pub crop_aspect: AspectRatioPreset,
    pub crop_rect_px: Option<(u32, u32, u32, u32)>,
    pub ocr_blocks: Option<&'a [OcrTextBlock]>,
    pub selected_ocr_words: Option<&'a HashSet<(usize, usize)>>,
}

impl<'a> InteractiveViewport<'a> {
    pub fn compute_placement(&self, bounds: Rectangle) -> ImagePlacement {
        compute_image_placement(
            bounds,
            self.img_width,
            self.img_height,
            self.zoom_mode,
            self.zoom_scale,
            self.pan_x,
            self.pan_y,
            self.crop_enabled,
        )
    }

    fn effective_crop_px(&self) -> (u32, u32, u32, u32) {
        self.crop_rect_px
            .unwrap_or((0, 0, self.img_width.max(1), self.img_height.max(1)))
    }

    fn crop_screen_rect(&self, img_rect: Rectangle) -> Rectangle {
        let (cx, cy, cw, ch) = self.effective_crop_px();
        let iw = self.img_width.max(1) as f32;
        let ih = self.img_height.max(1) as f32;

        Rectangle {
            x: img_rect.x + (cx as f32 / iw) * img_rect.width,
            y: img_rect.y + (cy as f32 / ih) * img_rect.height,
            width: ((cw as f32 / iw) * img_rect.width).max(4.0),
            height: ((ch as f32 / ih) * img_rect.height).max(4.0),
        }
    }

    fn hit_test_crop_handle(&self, pos: Point, crop_scr: Rectangle) -> CropDragHandle {
        let grab_radius = 12.0;
        let left = crop_scr.x;
        let right = crop_scr.x + crop_scr.width;
        let top = crop_scr.y;
        let bottom = crop_scr.y + crop_scr.height;

        let near_l = (pos.x - left).abs() <= grab_radius;
        let near_r = (pos.x - right).abs() <= grab_radius;
        let near_t = (pos.y - top).abs() <= grab_radius;
        let near_b = (pos.y - bottom).abs() <= grab_radius;

        let within_x = pos.x >= left - grab_radius && pos.x <= right + grab_radius;
        let within_y = pos.y >= top - grab_radius && pos.y <= bottom + grab_radius;

        if near_l && near_t {
            CropDragHandle::TopLeft
        } else if near_r && near_t {
            CropDragHandle::TopRight
        } else if near_l && near_b {
            CropDragHandle::BottomLeft
        } else if near_r && near_b {
            CropDragHandle::BottomRight
        } else if near_t && within_x {
            CropDragHandle::TopEdge
        } else if near_b && within_x {
            CropDragHandle::BottomEdge
        } else if near_l && within_y {
            CropDragHandle::LeftEdge
        } else if near_r && within_y {
            CropDragHandle::RightEdge
        } else if crop_scr.contains(pos) {
            CropDragHandle::MoveInside
        } else {
            CropDragHandle::NewSelection
        }
    }

    fn screen_to_image_px(&self, pt: Point, img_rect: Rectangle) -> (i32, i32) {
        let rel_x = ((pt.x - img_rect.x) / img_rect.width.max(1.0)).clamp(0.0, 1.0);
        let rel_y = ((pt.y - img_rect.y) / img_rect.height.max(1.0)).clamp(0.0, 1.0);
        let px = (rel_x * self.img_width as f32).round() as i32;
        let py = (rel_y * self.img_height as f32).round() as i32;
        (px, py)
    }

    fn ocr_cutouts(&self, img_rect: Rectangle) -> Vec<Rectangle> {
        let Some(blocks) = self.ocr_blocks else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for b in blocks {
            if b.line_boxes.is_empty() {
                let r = norm_box_to_screen(&b.bbox, img_rect);
                out.push(pad_rect_inside(r, 6.0, 4.0, img_rect));
            } else {
                for lb in &b.line_boxes {
                    let r = norm_box_to_screen(lb, img_rect);
                    out.push(pad_rect_inside(r, 6.0, 4.0, img_rect));
                }
            }
        }
        out
    }

    fn hit_test_ocr_block(&self, pos: Point, img_rect: Rectangle) -> Option<usize> {
        let blocks = self.ocr_blocks?;
        for b in blocks {
            if b.line_boxes.is_empty() {
                let r = pad_rect_inside(norm_box_to_screen(&b.bbox, img_rect), 6.0, 4.0, img_rect);
                if r.contains(pos) {
                    return Some(b.id);
                }
            } else {
                for lb in &b.line_boxes {
                    let r = pad_rect_inside(norm_box_to_screen(lb, img_rect), 6.0, 4.0, img_rect);
                    if r.contains(pos) {
                        return Some(b.id);
                    }
                }
            }
        }
        None
    }

    /// Global keyboard shortcut mapper called solely from `AetherApp::subscription()` when no
    /// text input has captured the key event.
    pub fn map_key_to_message(key: Key, modifiers: Modifiers) -> Option<Message> {
        if modifiers.command() && modifiers.shift() {
            match key.as_ref() {
                Key::Character("o") | Key::Character("O") => return Some(Message::RunOcrCurrent),
                Key::Character("s") | Key::Character("S") => return Some(Message::RequestSaveAs),
                Key::Character("z") | Key::Character("Z") => return Some(Message::RedoEdit),
                _ => {}
            }
        }

        if modifiers.command() {
            match key.as_ref() {
                Key::Character("o") | Key::Character("O") => {
                    return Some(Message::RequestOpenFiles)
                }
                Key::Character("s") | Key::Character("S") => return Some(Message::RequestSaveAs),
                Key::Character("c") | Key::Character("C") => {
                    return Some(Message::CopyOcrSelection)
                }
                Key::Character("f") | Key::Character("F") => return Some(Message::OpenSearch),
                Key::Character("z") | Key::Character("Z") => return Some(Message::UndoEdit),
                Key::Character("y") | Key::Character("Y") => return Some(Message::RedoEdit),
                Key::Character("r") | Key::Character("R") => {
                    return Some(Message::ApplyEdit(
                        aether_editing::EditOperation::Rotate90Cw,
                    ))
                }
                Key::Character("0") => return Some(Message::SetZoomMode(ZoomMode::FitWindow)),
                Key::Character("1") => return Some(Message::SetZoomMode(ZoomMode::ActualSize)),
                Key::Character("+") | Key::Character("=") => return Some(Message::ZoomIn),
                Key::Character("-") => return Some(Message::ZoomOut),
                Key::Named(Named::ArrowRight) => return Some(Message::NextChapter),
                Key::Named(Named::ArrowLeft) => return Some(Message::PrevChapter),
                _ => {}
            }
        }

        match key.as_ref() {
            Key::Named(Named::Escape) => Some(Message::HandleEscape),
            Key::Named(Named::ArrowRight) | Key::Named(Named::PageDown) => Some(Message::NextItem),
            Key::Named(Named::ArrowLeft) | Key::Named(Named::PageUp) => Some(Message::PrevItem),
            Key::Character("[") => Some(Message::PrevChapter),
            Key::Character("]") => Some(Message::NextChapter),
            Key::Character("j") | Key::Character("J") | Key::Named(Named::ArrowDown) => {
                Some(Message::DocWheelScroll {
                    delta_px: 140.0,
                    vp_w: 0.0,
                    vp_h: 0.0,
                })
            }
            Key::Character("k") | Key::Character("K") | Key::Named(Named::ArrowUp) => {
                Some(Message::DocWheelScroll {
                    delta_px: -140.0,
                    vp_w: 0.0,
                    vp_h: 0.0,
                })
            }
            Key::Named(Named::Space) => {
                if modifiers.shift() {
                    Some(Message::PrevItem)
                } else {
                    Some(Message::NextItem)
                }
            }
            Key::Named(Named::Home) => Some(Message::SelectIndex(0)),
            Key::Character("d") | Key::Character("D") if !modifiers.command() => {
                Some(Message::CycleDocLayoutMode)
            }
            Key::Character("r") | Key::Character("R") if !modifiers.command() => {
                Some(Message::ToggleReadingDirection)
            }
            Key::Named(Named::Tab) | Key::Character("b") | Key::Character("B") => {
                Some(Message::ToggleSidebar)
            }
            Key::Named(Named::F11) | Key::Character("f") | Key::Character("F")
                if !modifiers.command() =>
            {
                Some(Message::ToggleFullscreen)
            }
            Key::Named(Named::F12) => Some(Message::ToggleDiagnosticsModal),
            Key::Named(Named::Enter) => Some(Message::CommitCrop),
            Key::Character("i") | Key::Character("I") => Some(Message::ToggleInfoPanel),
            Key::Character("e") | Key::Character("E") => {
                Some(Message::SetMode(aether_core::AppMode::ImageEditor))
            }
            Key::Character("+") | Key::Character("=") => Some(Message::ZoomIn),
            Key::Character("-") => Some(Message::ZoomOut),
            Key::Character("0") => Some(Message::SetZoomMode(ZoomMode::FitWindow)),
            Key::Character("1") => Some(Message::SetZoomMode(ZoomMode::ActualSize)),
            _ => None,
        }
    }

    fn apply_aspect_locked_crop(
        handle: CropDragHandle,
        sx: i32,
        sy: i32,
        sw: i32,
        sh: i32,
        start_px: i32,
        start_py: i32,
        cur_x: i32,
        cur_y: i32,
        max_w: i32,
        max_h: i32,
        aspect: AspectRatioPreset,
    ) -> (u32, u32, u32, u32) {
        let min_dim = 16;
        let dx = cur_x - start_px;
        let dy = cur_y - start_py;

        let Some((rw, rh)) = aspect.ratio() else {
            let (mut nx, mut ny, mut nw, mut nh) = match handle {
                CropDragHandle::MoveInside => (
                    (sx + dx).clamp(0, (max_w - sw).max(0)),
                    (sy + dy).clamp(0, (max_h - sh).max(0)),
                    sw,
                    sh,
                ),
                CropDragHandle::LeftEdge => {
                    let nl = (sx + dx).clamp(0, sx + sw - min_dim);
                    (nl, sy, (sx + sw) - nl, sh)
                }
                CropDragHandle::RightEdge => (sx, sy, (sw + dx).clamp(min_dim, max_w - sx), sh),
                CropDragHandle::TopEdge => {
                    let nt = (sy + dy).clamp(0, sy + sh - min_dim);
                    (sx, nt, sw, (sy + sh) - nt)
                }
                CropDragHandle::BottomEdge => (sx, sy, sw, (sh + dy).clamp(min_dim, max_h - sy)),
                CropDragHandle::TopLeft => {
                    let nl = (sx + dx).clamp(0, sx + sw - min_dim);
                    let nt = (sy + dy).clamp(0, sy + sh - min_dim);
                    (nl, nt, (sx + sw) - nl, (sy + sh) - nt)
                }
                CropDragHandle::TopRight => {
                    let nw = (sw + dx).clamp(min_dim, max_w - sx);
                    let nt = (sy + dy).clamp(0, sy + sh - min_dim);
                    (sx, nt, nw, (sy + sh) - nt)
                }
                CropDragHandle::BottomLeft => {
                    let nl = (sx + dx).clamp(0, sx + sw - min_dim);
                    let nh = (sh + dy).clamp(min_dim, max_h - sy);
                    (nl, sy, (sx + sw) - nl, nh)
                }
                CropDragHandle::BottomRight => (
                    sx,
                    sy,
                    (sw + dx).clamp(min_dim, max_w - sx),
                    (sh + dy).clamp(min_dim, max_h - sy),
                ),
                CropDragHandle::NewSelection => {
                    let x0 = start_px.min(cur_x).clamp(0, max_w - 1);
                    let y0 = start_py.min(cur_y).clamp(0, max_h - 1);
                    let w0 = (start_px - cur_x).abs().max(min_dim).min(max_w - x0);
                    let h0 = (start_py - cur_y).abs().max(min_dim).min(max_h - y0);
                    (x0, y0, w0, h0)
                }
                CropDragHandle::None => (sx, sy, sw, sh),
            };
            nx = nx.clamp(0, (max_w - 1).max(0));
            ny = ny.clamp(0, (max_h - 1).max(0));
            nw = nw.clamp(1, (max_w - nx).max(1));
            nh = nh.clamp(1, (max_h - ny).max(1));
            return (nx as u32, ny as u32, nw as u32, nh as u32);
        };

        let ar = rw as f32 / rh as f32;
        if handle == CropDragHandle::MoveInside {
            let nx = (sx + dx).clamp(0, (max_w - sw).max(0));
            let ny = (sy + dy).clamp(0, (max_h - sh).max(0));
            return (nx as u32, ny as u32, sw.max(1) as u32, sh.max(1) as u32);
        }

        let (nx, ny, nw, nh) = match handle {
            CropDragHandle::BottomRight => {
                let (ax, ay) = (sx, sy);
                let max_valid_w = ((max_w - ax).max(min_dim) as f32)
                    .min((max_h - ay).max(min_dim) as f32 * ar);
                let w = ((sw + dx) as f32)
                    .max((sh + dy) as f32 * ar)
                    .clamp(min_dim as f32, max_valid_w);
                (ax, ay, w.round() as i32, (w / ar).round() as i32)
            }
            CropDragHandle::TopLeft => {
                let (ax, ay) = (sx + sw, sy + sh);
                let max_valid_w = (ax.max(min_dim) as f32).min(ay.max(min_dim) as f32 * ar);
                let w = ((sw - dx) as f32)
                    .max((sh - dy) as f32 * ar)
                    .clamp(min_dim as f32, max_valid_w);
                let (wi, hi) = (w.round() as i32, (w / ar).round() as i32);
                (ax - wi, ay - hi, wi, hi)
            }
            CropDragHandle::TopRight => {
                let (ax, ay) = (sx, sy + sh);
                let max_valid_w =
                    ((max_w - ax).max(min_dim) as f32).min(ay.max(min_dim) as f32 * ar);
                let w = ((sw + dx) as f32)
                    .max((sh - dy) as f32 * ar)
                    .clamp(min_dim as f32, max_valid_w);
                let (wi, hi) = (w.round() as i32, (w / ar).round() as i32);
                (ax, ay - hi, wi, hi)
            }
            CropDragHandle::BottomLeft => {
                let (ax, ay) = (sx + sw, sy);
                let max_valid_w =
                    (ax.max(min_dim) as f32).min((max_h - ay).max(min_dim) as f32 * ar);
                let w = ((sw - dx) as f32)
                    .max((sh + dy) as f32 * ar)
                    .clamp(min_dim as f32, max_valid_w);
                let (wi, hi) = (w.round() as i32, (w / ar).round() as i32);
                (ax - wi, ay, wi, hi)
            }
            CropDragHandle::LeftEdge | CropDragHandle::RightEdge => {
                let anchor_x = if handle == CropDragHandle::LeftEdge {
                    sx + sw
                } else {
                    sx
                };
                let avail_w = if handle == CropDragHandle::LeftEdge {
                    anchor_x
                } else {
                    max_w - anchor_x
                };
                let max_valid_w = (avail_w as f32).min(max_h as f32 * ar);
                let target_w = if handle == CropDragHandle::LeftEdge {
                    sw - dx
                } else {
                    sw + dx
                };
                let w = (target_w as f32).clamp(min_dim as f32, max_valid_w.max(min_dim as f32));
                let (wi, hi) = (w.round() as i32, (w / ar).round() as i32);
                let cy = (sy + sh / 2 - hi / 2).clamp(0, (max_h - hi).max(0));
                let nx = if handle == CropDragHandle::LeftEdge {
                    anchor_x - wi
                } else {
                    anchor_x
                };
                (nx, cy, wi, hi)
            }
            CropDragHandle::TopEdge | CropDragHandle::BottomEdge => {
                let anchor_y = if handle == CropDragHandle::TopEdge {
                    sy + sh
                } else {
                    sy
                };
                let avail_h = if handle == CropDragHandle::TopEdge {
                    anchor_y
                } else {
                    max_h - anchor_y
                };
                let max_valid_h = (avail_h as f32).min(max_w as f32 / ar);
                let target_h = if handle == CropDragHandle::TopEdge {
                    sh - dy
                } else {
                    sh + dy
                };
                let h = (target_h as f32).clamp(min_dim as f32, max_valid_h.max(min_dim as f32));
                let (wi, hi) = ((h * ar).round() as i32, h.round() as i32);
                let cx = (sx + sw / 2 - wi / 2).clamp(0, (max_w - wi).max(0));
                let ny = if handle == CropDragHandle::TopEdge {
                    anchor_y - hi
                } else {
                    anchor_y
                };
                (cx, ny, wi, hi)
            }
            CropDragHandle::NewSelection => {
                let right_dir = cur_x >= start_px;
                let down_dir = cur_y >= start_py;
                let avail_w = if right_dir {
                    max_w - start_px
                } else {
                    start_px
                };
                let avail_h = if down_dir {
                    max_h - start_py
                } else {
                    start_py
                };
                let max_valid_w = (avail_w as f32).min(avail_h as f32 * ar);
                let raw_w = (cur_x - start_px).abs() as f32;
                let raw_h_w = (cur_y - start_py).abs() as f32 * ar;
                let w = raw_w.max(raw_h_w).clamp(min_dim as f32, max_valid_w.max(1.0));
                let (wi, hi) = (w.round() as i32, (w / ar).round() as i32);
                let nx = if right_dir { start_px } else { start_px - wi };
                let ny = if down_dir { start_py } else { start_py - hi };
                (nx, ny, wi, hi)
            }
            CropDragHandle::None | CropDragHandle::MoveInside => (sx, sy, sw, sh),
        };

        let cx = nx.clamp(0, (max_w - 1).max(0));
        let cy = ny.clamp(0, (max_h - 1).max(0));
        let cw = nw.clamp(1, (max_w - cx).max(1));
        let ch = nh.clamp(1, (max_h - cy).max(1));
        (cx as u32, cy as u32, cw as u32, ch as u32)
    }
}

impl<'a, Theme, Renderer> Widget<Message, Theme, Renderer> for InteractiveViewport<'a>
where
    Renderer: renderer::Renderer + ImageRenderer<Handle = ImageHandle>,
{
    fn tag(&self) -> widget::tree::Tag {
        widget::tree::Tag::of::<ViewportInteractionState>()
    }

    fn state(&self) -> widget::tree::State {
        widget::tree::State::new(ViewportInteractionState::default())
    }

    fn size(&self) -> Size<Length> {
        Size {
            width: Length::Fill,
            height: Length::Fill,
        }
    }

    fn layout(
        &self,
        _tree: &mut widget::Tree,
        _renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        layout::Node::new(limits.max())
    }

    fn on_event(
        &mut self,
        tree: &mut widget::Tree,
        event: Event,
        layout: Layout<'_>,
        cursor: Cursor,
        _renderer: &Renderer,
        _clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        _viewport: &Rectangle,
    ) -> iced::event::Status {
        let bounds = layout.bounds();
        let state = tree.state.downcast_mut::<ViewportInteractionState>();

        if self.is_fullscreen {
            if let Event::Mouse(mouse::Event::CursorMoved { position }) = &event {
                let is_top = position.y - bounds.y < 52.0 && bounds.contains(*position);
                if is_top != state.last_top_hover {
                    state.last_top_hover = is_top;
                    shell.publish(Message::FullscreenCursorTop(is_top));
                }
            }
        } else if state.last_top_hover {
            state.last_top_hover = false;
        }

        if self.primary_handle.is_none() {
            return iced::event::Status::Ignored;
        }

        let placement = self.compute_placement(bounds);
        let ocr_active = self.ocr_blocks.is_some() && !self.crop_enabled;

        match event {
            Event::Mouse(mouse::Event::WheelScrolled { delta }) => {
                if let Some(cursor_pos) = cursor.position_over(bounds) {
                    let lines = match delta {
                        ScrollDelta::Lines { y, .. } => y,
                        ScrollDelta::Pixels { y, .. } => y / 32.0,
                    };
                    if lines.abs() > 0.001 {
                        let (next_scale, next_pan_x, next_pan_y, snap_fit) = compute_wheel_zoom(
                            bounds,
                            self.img_width,
                            self.img_height,
                            placement,
                            cursor_pos,
                            lines,
                        );
                        if snap_fit {
                            shell.publish(Message::SetZoomMode(ZoomMode::FitWindow));
                        } else {
                            shell.publish(Message::ViewportZoomAt {
                                scale: next_scale,
                                pan_x: next_pan_x,
                                pan_y: next_pan_y,
                            });
                        }
                        return iced::event::Status::Captured;
                    }
                }
            }

            Event::Mouse(mouse::Event::ButtonPressed(Button::Left)) => {
                if let Some(pos) = cursor.position_over(bounds) {
                    if ocr_active {
                        if let Some(_hit) = self.hit_test_ocr_block(pos, placement.img_rect) {
                            state.ocr_selecting = true;
                            state.ocr_drag_start = pos;
                            state.ocr_drag_current = pos;
                            return iced::event::Status::Captured;
                        } else {
                            // Dragging on dimmed space clears selection or pans if zoomed.
                            shell.publish(Message::OcrClearSelection);
                            if placement.max_pan_x > 0.5 || placement.max_pan_y > 0.5 {
                                state.is_panning = true;
                                state.drag_start_cursor = pos;
                                state.drag_start_pan =
                                    (placement.clamped_pan_x, placement.clamped_pan_y);
                            } else {
                                state.ocr_selecting = true;
                                state.ocr_drag_start = pos;
                                state.ocr_drag_current = pos;
                            }
                            return iced::event::Status::Captured;
                        }
                    }

                    let now = Instant::now();
                    if !self.crop_enabled {
                        if let Some(prev) = state.last_click_instant {
                            if now.duration_since(prev).as_millis() < 300 {
                                state.last_click_instant = None;
                                shell.publish(Message::ToggleFullscreen);
                                return iced::event::Status::Captured;
                            }
                        }
                        state.last_click_instant = Some(now);
                    }

                    if self.crop_enabled {
                        let crop_scr = self.crop_screen_rect(placement.img_rect);
                        state.active_crop_handle = self.hit_test_crop_handle(pos, crop_scr);
                        state.crop_start_cursor_px =
                            self.screen_to_image_px(pos, placement.img_rect);
                        let (cx, cy, cw, ch) = self.effective_crop_px();
                        state.crop_start_rect = (cx as i32, cy as i32, cw as i32, ch as i32);
                        return iced::event::Status::Captured;
                    } else if placement.max_pan_x > 0.5 || placement.max_pan_y > 0.5 {
                        state.is_panning = true;
                        state.drag_start_cursor = pos;
                        state.drag_start_pan = (placement.clamped_pan_x, placement.clamped_pan_y);
                        return iced::event::Status::Captured;
                    }
                }
            }

            Event::Mouse(mouse::Event::CursorMoved { position }) => {
                if state.ocr_selecting {
                    state.ocr_drag_current = position;
                    let drag_x = (state.ocr_drag_current.x - state.ocr_drag_start.x).abs();
                    let drag_y = (state.ocr_drag_current.y - state.ocr_drag_start.y).abs();
                    if drag_x > 4.0 || drag_y > 4.0 {
                        if let Some(blocks) = self.ocr_blocks {
                            let sel_rect = Rectangle::new(
                                Point::new(
                                    state.ocr_drag_start.x.min(position.x),
                                    state.ocr_drag_start.y.min(position.y),
                                ),
                                Size::new(drag_x.max(2.0), drag_y.max(2.0)),
                            );
                            let mut selected = HashSet::new();
                            for b in blocks {
                                for (wi, w) in b.words.iter().enumerate() {
                                    let wr = pad_rect_inside(
                                        norm_box_to_screen(&w.bbox, placement.img_rect),
                                        3.0,
                                        2.0,
                                        placement.img_rect,
                                    );
                                    if rect_intersects(sel_rect, wr) {
                                        selected.insert((b.id, wi));
                                    }
                                }
                            }
                            shell.publish(Message::OcrSetSelectedWords(selected));
                        }
                    }
                    return iced::event::Status::Captured;
                }

                if self.crop_enabled && state.active_crop_handle != CropDragHandle::None {
                    let (cur_x, cur_y) = self.screen_to_image_px(position, placement.img_rect);
                    let (sx, sy, sw, sh) = state.crop_start_rect;
                    let (nx, ny, nw, nh) = Self::apply_aspect_locked_crop(
                        state.active_crop_handle,
                        sx,
                        sy,
                        sw,
                        sh,
                        state.crop_start_cursor_px.0,
                        state.crop_start_cursor_px.1,
                        cur_x,
                        cur_y,
                        self.img_width as i32,
                        self.img_height as i32,
                        self.crop_aspect,
                    );
                    shell.publish(Message::InteractiveCropChanged {
                        x: nx,
                        y: ny,
                        w: nw,
                        h: nh,
                    });
                    return iced::event::Status::Captured;
                }

                if state.is_panning {
                    let raw_x = state.drag_start_pan.0 + (position.x - state.drag_start_cursor.x);
                    let raw_y = state.drag_start_pan.1 + (position.y - state.drag_start_cursor.y);

                    let clamped_x = raw_x.clamp(-placement.max_pan_x, placement.max_pan_x);
                    let clamped_y = raw_y.clamp(-placement.max_pan_y, placement.max_pan_y);

                    if (raw_x - clamped_x).abs() > 0.01 {
                        state.drag_start_cursor.x = position.x;
                        state.drag_start_pan.0 = clamped_x;
                    }
                    if (raw_y - clamped_y).abs() > 0.01 {
                        state.drag_start_cursor.y = position.y;
                        state.drag_start_pan.1 = clamped_y;
                    }

                    shell.publish(Message::ViewportPan {
                        pan_x: clamped_x,
                        pan_y: clamped_y,
                    });
                    return iced::event::Status::Captured;
                }
            }

            Event::Mouse(mouse::Event::ButtonReleased(Button::Left)) => {
                if state.ocr_selecting {
                    state.ocr_selecting = false;
                    let dx = (state.ocr_drag_current.x - state.ocr_drag_start.x).abs();
                    let dy = (state.ocr_drag_current.y - state.ocr_drag_start.y).abs();
                    if dx <= 4.0 && dy <= 4.0 {
                        if let Some(block_id) =
                            self.hit_test_ocr_block(state.ocr_drag_start, placement.img_rect)
                        {
                            shell.publish(Message::OcrSelectBlockWords(block_id));
                        }
                    }
                    return iced::event::Status::Captured;
                }
                if state.is_panning || state.active_crop_handle != CropDragHandle::None {
                    state.is_panning = false;
                    state.active_crop_handle = CropDragHandle::None;
                    return iced::event::Status::Captured;
                }
            }

            _ => {}
        }

        iced::event::Status::Ignored
    }

    fn mouse_interaction(
        &self,
        tree: &widget::Tree,
        layout: Layout<'_>,
        cursor: Cursor,
        _viewport: &Rectangle,
        _renderer: &Renderer,
    ) -> mouse::Interaction {
        let state = tree.state.downcast_ref::<ViewportInteractionState>();
        if state.is_panning {
            return mouse::Interaction::Grabbing;
        }
        if state.ocr_selecting {
            return mouse::Interaction::Text;
        }
        if self.primary_handle.is_some() {
            if let Some(pos) = cursor.position_over(layout.bounds()) {
                let placement = self.compute_placement(layout.bounds());
                if self.ocr_blocks.is_some()
                    && !self.crop_enabled
                    && self.hit_test_ocr_block(pos, placement.img_rect).is_some()
                {
                    return mouse::Interaction::Text;
                }
                if self.crop_enabled {
                    let crop_scr = self.crop_screen_rect(placement.img_rect);
                    let handle = if state.active_crop_handle != CropDragHandle::None {
                        state.active_crop_handle
                    } else {
                        self.hit_test_crop_handle(pos, crop_scr)
                    };
                    return match handle {
                        CropDragHandle::LeftEdge | CropDragHandle::RightEdge => {
                            mouse::Interaction::ResizingHorizontally
                        }
                        CropDragHandle::TopEdge | CropDragHandle::BottomEdge => {
                            mouse::Interaction::ResizingVertically
                        }
                        CropDragHandle::MoveInside => mouse::Interaction::Grab,
                        _ => mouse::Interaction::Crosshair,
                    };
                }
                if placement.max_pan_x > 0.5 || placement.max_pan_y > 0.5 {
                    return mouse::Interaction::Grab;
                }
            }
        }
        mouse::Interaction::default()
    }

    fn draw(
        &self,
        tree: &widget::Tree,
        renderer: &mut Renderer,
        _theme: &Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        cursor: Cursor,
        _viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        let state = tree.state.downcast_ref::<ViewportInteractionState>();
        let bg = if self.is_fullscreen {
            Color::BLACK
        } else {
            self.bg_color
        };

        renderer.fill_quad(
            Quad {
                bounds,
                border: Border::default(),
                shadow: Default::default(),
            },
            Background::Color(bg),
        );

        let Some(handle) = &self.primary_handle else {
            return;
        };

        let placement = self.compute_placement(bounds);
        let img_rect = placement.img_rect;

        renderer.with_layer(bounds, |renderer| {
            let filter = if placement.effective_scale >= 3.0 {
                iced::widget::image::FilterMethod::Nearest
            } else {
                iced::widget::image::FilterMethod::Linear
            };

            let image_primitive = iced::advanced::image::Image {
                handle: handle.clone(),
                filter_method: filter,
                rotation: iced::Radians(0.0),
                opacity: 1.0,
                snap: true,
            };

            renderer.draw_image(image_primitive, img_rect);
        });

        // Apple Live Text / Google Lens Spotlight OCR Overlay:
        // Dims all non-text pixels while keeping detected text at 100% bright natural colors!
        if !self.crop_enabled {
            if let Some(blocks) = self.ocr_blocks {
                if !blocks.is_empty() {
                    renderer.with_layer(bounds, |renderer| {
                        let cutouts = self.ocr_cutouts(img_rect);
                        let scrims = compute_scrim_rects(img_rect, &cutouts);
                        let dim = Background::Color(Color::from_rgba(0.0, 0.0, 0.0, 0.56));
                        for sr in scrims {
                            renderer.fill_quad(
                                Quad {
                                    bounds: sr,
                                    ..Default::default()
                                },
                                dim,
                            );
                        }

                        let hover_pos = cursor.position();
                        for r in &cutouts {
                            let is_hovered = hover_pos.map(|p| r.contains(p)).unwrap_or(false);
                            renderer.fill_quad(
                                Quad {
                                    bounds: *r,
                                    border: Border {
                                        color: if is_hovered {
                                            self.accent_color
                                        } else {
                                            Color::from_rgba(1.0, 1.0, 1.0, 0.36)
                                        },
                                        width: if is_hovered { 1.5 } else { 1.0 },
                                        radius: 4.0.into(),
                                    },
                                    shadow: Default::default(),
                                },
                                Background::Color(Color::TRANSPARENT),
                            );
                        }

                        // Highlight selected OCR words with translucent blue.
                        if let Some(sel) = self.selected_ocr_words {
                            if !sel.is_empty() {
                                for b in blocks {
                                    for (wi, w) in b.words.iter().enumerate() {
                                        if sel.contains(&(b.id, wi)) {
                                            let wr = pad_rect_inside(
                                                norm_box_to_screen(&w.bbox, img_rect),
                                                2.5,
                                                1.5,
                                                img_rect,
                                            );
                                            renderer.fill_quad(
                                                Quad {
                                                    bounds: wr,
                                                    border: Border {
                                                        color: self.accent_color,
                                                        width: 1.0,
                                                        radius: 3.0.into(),
                                                    },
                                                    shadow: Default::default(),
                                                },
                                                Background::Color(Color {
                                                    a: 0.34,
                                                    ..self.accent_color
                                                }),
                                            );
                                        }
                                    }
                                }
                            }
                        }

                        // Draw active drag-selection marquee.
                        if state.ocr_selecting {
                            let dx = (state.ocr_drag_current.x - state.ocr_drag_start.x).abs();
                            let dy = (state.ocr_drag_current.y - state.ocr_drag_start.y).abs();
                            if dx > 4.0 || dy > 4.0 {
                                let marquee = Rectangle::new(
                                    Point::new(
                                        state.ocr_drag_start.x.min(state.ocr_drag_current.x),
                                        state.ocr_drag_start.y.min(state.ocr_drag_current.y),
                                    ),
                                    Size::new(dx, dy),
                                );
                                renderer.fill_quad(
                                    Quad {
                                        bounds: marquee,
                                        border: Border {
                                            color: Color::from_rgb8(96, 165, 250),
                                            width: 1.2,
                                            radius: 2.0.into(),
                                        },
                                        shadow: Default::default(),
                                    },
                                    Background::Color(Color::from_rgba(0.23, 0.51, 0.96, 0.16)),
                                );
                            }
                        }
                    });
                }
            }
        }

        if self.crop_enabled {
            renderer.with_layer(bounds, |renderer| {
                let crop_screen = self.crop_screen_rect(img_rect);
                let scrims = compute_scrim_rects(img_rect, &[crop_screen]);
                let dim_color = Background::Color(Color::from_rgba(0.0, 0.0, 0.0, 0.68));
                for sr in scrims {
                    renderer.fill_quad(
                        Quad {
                            bounds: sr,
                            ..Default::default()
                        },
                        dim_color,
                    );
                }

                let grid_color = Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.28));
                for i in 1..=2 {
                    let gx = crop_screen.x + (crop_screen.width * (i as f32 / 3.0));
                    renderer.fill_quad(
                        Quad {
                            bounds: Rectangle {
                                x: gx,
                                y: crop_screen.y,
                                width: 1.0,
                                height: crop_screen.height,
                            },
                            ..Default::default()
                        },
                        grid_color,
                    );
                    let gy = crop_screen.y + (crop_screen.height * (i as f32 / 3.0));
                    renderer.fill_quad(
                        Quad {
                            bounds: Rectangle {
                                x: crop_screen.x,
                                y: gy,
                                width: crop_screen.width,
                                height: 1.0,
                            },
                            ..Default::default()
                        },
                        grid_color,
                    );
                }

                renderer.fill_quad(
                    Quad {
                        bounds: crop_screen,
                        border: Border {
                            color: Color::WHITE,
                            width: 2.0,
                            radius: 0.0.into(),
                        },
                        shadow: Default::default(),
                    },
                    Background::Color(Color::TRANSPARENT),
                );

                let handle_points = [
                    (crop_screen.x, crop_screen.y),
                    (crop_screen.x + crop_screen.width, crop_screen.y),
                    (crop_screen.x, crop_screen.y + crop_screen.height),
                    (
                        crop_screen.x + crop_screen.width,
                        crop_screen.y + crop_screen.height,
                    ),
                    (crop_screen.x + crop_screen.width * 0.5, crop_screen.y),
                    (
                        crop_screen.x + crop_screen.width * 0.5,
                        crop_screen.y + crop_screen.height,
                    ),
                    (crop_screen.x, crop_screen.y + crop_screen.height * 0.5),
                    (
                        crop_screen.x + crop_screen.width,
                        crop_screen.y + crop_screen.height * 0.5,
                    ),
                ];

                for (hx, hy) in handle_points {
                    renderer.fill_quad(
                        Quad {
                            bounds: Rectangle {
                                x: hx - 5.5,
                                y: hy - 5.5,
                                width: 11.0,
                                height: 11.0,
                            },
                            border: Border {
                                color: Color::from_rgb8(15, 23, 42),
                                width: 1.5,
                                radius: 2.0.into(),
                            },
                            shadow: Default::default(),
                        },
                        Background::Color(Color::WHITE),
                    );
                }
            });
        }
    }
}

impl<'a> From<InteractiveViewport<'a>> for Element<'a, Message> {
    fn from(vp: InteractiveViewport<'a>) -> Self {
        Element::new(vp)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pan_locked_to_zero_when_image_fits_viewport() {
        let vp = Rectangle::new(Point::ORIGIN, Size::new(1200.0, 800.0));
        let p = compute_image_placement(vp, 800, 600, ZoomMode::FitWindow, 1.0, 500.0, -300.0, false);
        assert_eq!(p.max_pan_x, 0.0);
        assert_eq!(p.max_pan_y, 0.0);
        assert_eq!(p.clamped_pan_x, 0.0);
        assert_eq!(p.clamped_pan_y, 0.0);
    }

    #[test]
    fn pan_clamped_strictly_inside_frame_when_zoomed() {
        let vp = Rectangle::new(Point::ORIGIN, Size::new(1000.0, 800.0));
        let p = compute_image_placement(vp, 1000, 800, ZoomMode::Custom, 2.0, 9999.0, -9999.0, false);
        assert_eq!(p.max_pan_x, 500.0);
        assert_eq!(p.max_pan_y, 400.0);
        assert_eq!(p.clamped_pan_x, 500.0);
        assert_eq!(p.clamped_pan_y, -400.0);
        assert!(p.img_rect.x <= vp.x && p.img_rect.x + p.img_rect.width >= vp.x + vp.width);
    }

    #[test]
    fn wheel_zoom_out_stays_in_frame_and_snaps_to_fit() {
        let vp = Rectangle::new(Point::ORIGIN, Size::new(1000.0, 800.0));
        let mut scale = 4.0_f32;
        let mut px = 800.0_f32;
        let mut py = -600.0_f32;
        let mut snapped = false;

        for _ in 0..40 {
            let placement =
                compute_image_placement(vp, 1000, 800, ZoomMode::Custom, scale, px, py, false);
            let (ns, npx, npy, is_fit) =
                compute_wheel_zoom(vp, 1000, 800, placement, Point::new(850.0, 100.0), -1.0);
            let check =
                compute_image_placement(vp, 1000, 800, ZoomMode::Custom, ns, npx, npy, false);
            assert!(npx.abs() <= check.max_pan_x + 0.01);
            assert!(npy.abs() <= check.max_pan_y + 0.01);
            scale = ns;
            px = npx;
            py = npy;
            if is_fit {
                snapped = true;
                break;
            }
        }
        assert!(snapped);
    }

    #[test]
    fn scrim_rects_cover_exact_non_overlapping_complement() {
        let bounds = Rectangle::new(Point::ORIGIN, Size::new(100.0, 100.0));
        let c1 = Rectangle::new(Point::new(10.0, 10.0), Size::new(20.0, 20.0)); // area 400
        let c2 = Rectangle::new(Point::new(60.0, 50.0), Size::new(30.0, 20.0)); // area 600
        let scrims = compute_scrim_rects(bounds, &[c1, c2]);
        let scrim_area: f32 = scrims.iter().map(|r| r.width * r.height).sum();
        assert!((scrim_area + 400.0 + 600.0 - 10_000.0).abs() < 0.5);
        for s in &scrims {
            assert!(!rect_intersects(*s, c1));
            assert!(!rect_intersects(*s, c2));
        }
    }
}
