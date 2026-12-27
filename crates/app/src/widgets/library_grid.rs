use crate::app::messages::Message;
use iced::advanced::image::Renderer as ImageRenderer;
use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer::{self, Quad};
use iced::advanced::text::Renderer as TextRenderer;
use iced::advanced::widget::{self, Widget};
use iced::advanced::{Clipboard, Shell, Text};
use iced::alignment::{Horizontal, Vertical};
use iced::mouse::{self, Button, Cursor, ScrollDelta};
use iced::widget::image::Handle as ImageHandle;
use iced::widget::text::{LineHeight, Shaping, Wrapping};
use iced::{
    Background, Border, Color, Element, Event, Length, Point, Rectangle, Shadow, Size, Vector,
};

pub const GRID_PADDING_X: f32 = 24.0;
pub const GRID_PADDING_Y: f32 = 16.0;
pub const GRID_GAP: f32 = 18.0;
pub const GRID_SCROLLBAR_W: f32 = 10.0;
pub const MIN_CARD_W: f32 = 184.0;
pub const MAX_CARD_W: f32 = 236.0;
pub const COVER_ASPECT_H_OVER_W: f32 = 1.40;
pub const CARD_FOOTER_H: f32 = 46.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LibraryGridMetrics {
    pub vp_w: f32,
    pub vp_h: f32,
    pub item_count: usize,
    pub cols: usize,
    pub rows: usize,
    pub card_w: f32,
    pub card_h: f32,
    pub cover_h: f32,
    pub grid_left: f32,
}

impl LibraryGridMetrics {
    pub fn compute(vp_w: f32, vp_h: f32, item_count: usize) -> Self {
        let safe_w = vp_w.max(MIN_CARD_W + GRID_PADDING_X * 2.0 + GRID_SCROLLBAR_W);
        let safe_h = vp_h.max(120.0);
        let avail_w = (safe_w - GRID_PADDING_X * 2.0 - GRID_SCROLLBAR_W).max(MIN_CARD_W);

        let cols = ((avail_w + GRID_GAP) / (MIN_CARD_W + GRID_GAP))
            .floor()
            .max(1.0) as usize;
        let raw_card_w = (avail_w - GRID_GAP * (cols.saturating_sub(1) as f32)) / cols as f32;
        let card_w = raw_card_w.clamp(MIN_CARD_W, MAX_CARD_W).round();
        let cover_h = (card_w * COVER_ASPECT_H_OVER_W).round();
        let card_h = cover_h + CARD_FOOTER_H;
        let used_w = cols as f32 * card_w + cols.saturating_sub(1) as f32 * GRID_GAP;
        let grid_left = ((safe_w - GRID_SCROLLBAR_W - used_w) * 0.5).max(GRID_PADDING_X);
        let rows = if item_count == 0 {
            0
        } else {
            item_count.div_ceil(cols)
        };

        Self {
            vp_w: safe_w,
            vp_h: safe_h,
            item_count,
            cols,
            rows,
            card_w,
            card_h,
            cover_h,
            grid_left,
        }
    }

    pub fn row_stride(&self) -> f64 {
        (self.card_h + GRID_GAP) as f64
    }

    pub fn total_height(&self) -> f64 {
        if self.rows == 0 {
            return 0.0;
        }
        GRID_PADDING_Y as f64 * 2.0
            + self.rows as f64 * self.card_h as f64
            + self.rows.saturating_sub(1) as f64 * GRID_GAP as f64
    }

    pub fn max_scroll(&self) -> f64 {
        (self.total_height() - self.vp_h as f64).max(0.0)
    }

    pub fn card_origin(&self, item_pos: usize) -> (f32, f64) {
        let row = item_pos / self.cols;
        let col = item_pos % self.cols;
        let x = self.grid_left + col as f32 * (self.card_w + GRID_GAP);
        let y = GRID_PADDING_Y as f64 + row as f64 * self.row_stride();
        (x, y)
    }

    /// Returns inclusive `(start, end)` visible item indices with a 1-row prefetch buffer.
    pub fn visible_item_range(&self, scroll_y: f64) -> Option<(usize, usize)> {
        if self.item_count == 0 {
            return None;
        }
        let stride = self.row_stride();
        let rel_top = (scroll_y - GRID_PADDING_Y as f64).max(0.0);
        let first_row = (rel_top / stride).floor() as usize;
        let first_row_buf = first_row.saturating_sub(1);

        let vis_bottom = (scroll_y + self.vp_h as f64 - GRID_PADDING_Y as f64).max(0.0);
        let last_row = (vis_bottom / stride).floor() as usize;
        let last_row_buf = (last_row + 1).min(self.rows - 1);

        let start = (first_row_buf * self.cols).min(self.item_count - 1);
        let end = ((last_row_buf + 1) * self.cols - 1).min(self.item_count - 1);
        Some((start, end))
    }

    pub fn center_scroll_y_for_item(&self, item_pos: usize) -> f64 {
        if self.item_count == 0 {
            return 0.0;
        }
        let clamped = item_pos.min(self.item_count - 1);
        let (_, y) = self.card_origin(clamped);
        let target = y + self.card_h as f64 * 0.5 - self.vp_h as f64 * 0.5;
        target.clamp(0.0, self.max_scroll())
    }

    pub fn hit_test(&self, pos: Point, bounds: Rectangle, scroll_y: f64) -> Option<usize> {
        if self.item_count == 0 {
            return None;
        }
        if pos.x >= bounds.x + bounds.width - GRID_SCROLLBAR_W - 4.0 {
            return None;
        }
        let rel_x = pos.x - bounds.x - self.grid_left;
        if rel_x < 0.0 {
            return None;
        }
        let col_stride = self.card_w + GRID_GAP;
        let col = (rel_x / col_stride).floor() as usize;
        if col >= self.cols {
            return None;
        }
        let in_col = rel_x - col as f32 * col_stride;
        if in_col > self.card_w {
            return None;
        }

        let doc_y = (pos.y - bounds.y) as f64 + scroll_y - GRID_PADDING_Y as f64;
        if doc_y < 0.0 {
            return None;
        }
        let row_stride = self.row_stride();
        let row = (doc_y / row_stride).floor() as usize;
        if row >= self.rows {
            return None;
        }
        let in_row = doc_y - row as f64 * row_stride;
        if in_row > self.card_h as f64 {
            return None;
        }

        let idx = row * self.cols + col;
        if idx < self.item_count {
            Some(idx)
        } else {
            None
        }
    }
}

#[derive(Clone)]
pub struct LibraryCardData {
    pub entry_index: usize,
    pub chapter_badge: String,
    pub title: String,
    pub badge: &'static str,
    pub badge_color: Color,
    pub cover: Option<(u32, u32, ImageHandle)>,
    pub is_active: bool,
    pub is_completed: bool,
    pub progress_ratio: Option<f32>,
    pub progress_label: String,
}

#[derive(Default)]
struct GridState {
    is_scrubbing: bool,
    last_bounds: (u32, u32),
    last_visible: Option<(usize, usize)>,
}

/// GPU-virtualized Manga/CBZ/PDF/Folder card grid with strict viewport clipping
/// (zero overlap over the Hero Header), deterministic cover + footer z-layering,
/// and unmistakable chapter number badges.
pub struct VirtualLibraryGrid<'a> {
    pub item_count: usize,
    pub scroll_y: f64,
    pub tracked: bool,
    pub bg_color: Color,
    pub card_bg_color: Color,
    pub border_color: Color,
    pub accent_color: Color,
    pub text_primary: Color,
    pub text_muted: Color,
    pub card_for: Box<dyn Fn(usize) -> LibraryCardData + 'a>,
}

impl<'a, Theme, Renderer> Widget<Message, Theme, Renderer> for VirtualLibraryGrid<'a>
where
    Renderer: renderer::Renderer + ImageRenderer<Handle = ImageHandle> + TextRenderer,
{
    fn tag(&self) -> widget::tree::Tag {
        widget::tree::Tag::of::<GridState>()
    }

    fn state(&self) -> widget::tree::State {
        widget::tree::State::new(GridState::default())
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
        let state = tree.state.downcast_mut::<GridState>();
        let rounded_bounds = (bounds.width.round() as u32, bounds.height.round() as u32);
        if rounded_bounds != state.last_bounds && bounds.width > 10.0 && bounds.height > 10.0 {
            state.last_bounds = rounded_bounds;
            shell.publish(Message::LibraryViewportBounds(bounds.width, bounds.height));
        }

        let metrics = LibraryGridMetrics::compute(bounds.width, bounds.height, self.item_count);
        let vis = metrics.visible_item_range(self.scroll_y);
        if vis != state.last_visible {
            state.last_visible = vis;
            if let Some((start, end)) = vis {
                shell.publish(Message::LibraryVisibleRange { start, end });
            }
        }

        if self.item_count == 0 {
            return iced::event::Status::Ignored;
        }

        let max_s = metrics.max_scroll();

        match event {
            Event::Mouse(mouse::Event::WheelScrolled { delta }) => {
                if cursor.is_over(bounds) && max_s > 0.5 {
                    let dy = match delta {
                        ScrollDelta::Lines { y, .. } => -y as f64 * 120.0,
                        ScrollDelta::Pixels { y, .. } => -y as f64,
                    };
                    shell.publish(Message::LibraryScrollWheel(dy));
                    return iced::event::Status::Captured;
                }
            }
            Event::Mouse(mouse::Event::ButtonPressed(Button::Left)) => {
                if let Some(pos) = cursor.position_over(bounds) {
                    if max_s > 0.5 && pos.x >= bounds.x + bounds.width - GRID_SCROLLBAR_W - 6.0 {
                        state.is_scrubbing = true;
                        let ratio =
                            ((pos.y - bounds.y) / bounds.height.max(1.0)).clamp(0.0, 1.0) as f64;
                        shell.publish(Message::LibraryScrollToY(ratio * max_s));
                        return iced::event::Status::Captured;
                    }
                    if let Some(item_pos) = metrics.hit_test(pos, bounds, self.scroll_y) {
                        let card = (self.card_for)(item_pos);
                        shell.publish(Message::OpenLibraryItem(card.entry_index));
                        return iced::event::Status::Captured;
                    }
                }
            }
            Event::Mouse(mouse::Event::ButtonPressed(Button::Right)) => {
                if self.tracked {
                    if let Some(pos) = cursor.position_over(bounds) {
                        if let Some(item_pos) = metrics.hit_test(pos, bounds, self.scroll_y) {
                            let card = (self.card_for)(item_pos);
                            shell.publish(Message::ToggleChapterRead(card.entry_index));
                            return iced::event::Status::Captured;
                        }
                    }
                }
            }
            Event::Mouse(mouse::Event::CursorMoved { position }) => {
                if state.is_scrubbing && max_s > 0.5 {
                    let ratio =
                        ((position.y - bounds.y) / bounds.height.max(1.0)).clamp(0.0, 1.0) as f64;
                    shell.publish(Message::LibraryScrollToY(ratio * max_s));
                    return iced::event::Status::Captured;
                }
            }
            Event::Mouse(mouse::Event::ButtonReleased(Button::Left)) => {
                if state.is_scrubbing {
                    state.is_scrubbing = false;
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
        let state = tree.state.downcast_ref::<GridState>();
        if state.is_scrubbing {
            return mouse::Interaction::Grabbing;
        }
        let bounds = layout.bounds();
        if let Some(pos) = cursor.position_over(bounds) {
            let metrics = LibraryGridMetrics::compute(bounds.width, bounds.height, self.item_count);
            if metrics.max_scroll() > 0.5
                && pos.x >= bounds.x + bounds.width - GRID_SCROLLBAR_W - 6.0
            {
                return mouse::Interaction::Pointer;
            }
            if metrics.hit_test(pos, bounds, self.scroll_y).is_some() {
                return mouse::Interaction::Pointer;
            }
        }
        mouse::Interaction::default()
    }

    fn draw(
        &self,
        _tree: &widget::Tree,
        renderer: &mut Renderer,
        _theme: &Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        cursor: Cursor,
        viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        let Some(clip_root) = bounds.intersection(viewport) else {
            return;
        };

        renderer.fill_quad(
            Quad {
                bounds: clip_root,
                border: Border::default(),
                shadow: Shadow::default(),
            },
            Background::Color(self.bg_color),
        );

        if self.item_count == 0 {
            renderer.fill_text(
                Text {
                    content: "No chapters match your filter.".into(),
                    bounds: Size::new(bounds.width, 40.0),
                    size: renderer.default_size() * 1.0,
                    line_height: LineHeight::default(),
                    font: renderer.default_font(),
                    horizontal_alignment: Horizontal::Center,
                    vertical_alignment: Vertical::Center,
                    shaping: Shaping::Advanced,
                    wrapping: Wrapping::None,
                },
                Point::new(bounds.center_x(), bounds.y + 84.0),
                self.text_muted,
                clip_root,
            );
            return;
        }

        let metrics = LibraryGridMetrics::compute(bounds.width, bounds.height, self.item_count);
        let Some((start, end)) = metrics.visible_item_range(self.scroll_y) else {
            return;
        };
        let max_s = metrics.max_scroll();

        renderer.with_layer(clip_root, |renderer| {
            for pos in start..=end {
                let (cx, doc_cy) = metrics.card_origin(pos);
                let cy = bounds.y + (doc_cy - self.scroll_y) as f32;
                let card_rect = Rectangle::new(
                    Point::new(bounds.x + cx, cy),
                    Size::new(metrics.card_w, metrics.card_h),
                );
                let Some(clipped_card) = card_rect.intersection(&clip_root) else {
                    continue;
                };

                let cover_rect = Rectangle::new(
                    Point::new(card_rect.x, card_rect.y),
                    Size::new(card_rect.width, metrics.cover_h),
                );
                let footer_rect = Rectangle::new(
                    Point::new(card_rect.x, card_rect.y + metrics.cover_h),
                    Size::new(card_rect.width, CARD_FOOTER_H),
                );

                let data = (self.card_for)(pos);
                let hovered = cursor.is_over(clipped_card);

                // Base card shadow & background strictly clipped to visible viewport
                renderer.fill_quad(
                    Quad {
                        bounds: card_rect,
                        border: Border {
                            color: Color::TRANSPARENT,
                            width: 0.0,
                            radius: 10.0.into(),
                        },
                        shadow: Shadow {
                            color: Color::from_rgba(
                                0.0,
                                0.0,
                                0.0,
                                if hovered { 0.55 } else { 0.34 },
                            ),
                            offset: Vector::new(0.0, if hovered { 7.0 } else { 4.0 }),
                            blur_radius: if hovered { 16.0 } else { 9.0 },
                        },
                    },
                    Background::Color(self.card_bg_color),
                );

                if let Some(clipped_cover) = cover_rect.intersection(&clip_root) {
                    // Layer 1: Cover image ONLY (strictly inside clipped_cover)
                    renderer.with_layer(clipped_cover, |renderer| {
                        if let Some((tw, th, handle)) = data.cover {
                            let img_asp = (tw.max(1) as f32) / (th.max(1) as f32);
                            let box_asp = cover_rect.width / cover_rect.height.max(1.0);
                            let (dw, dh) = if (0.45..=1.18).contains(&img_asp) {
                                // Smart cover-fill for portrait manga covers
                                if img_asp > box_asp {
                                    (cover_rect.height * img_asp, cover_rect.height)
                                } else {
                                    (cover_rect.width, cover_rect.width / img_asp)
                                }
                            } else if img_asp > box_asp {
                                (cover_rect.width, cover_rect.width / img_asp)
                            } else {
                                (cover_rect.height * img_asp, cover_rect.height)
                            };
                            let fitted = Rectangle::new(
                                Point::new(
                                    cover_rect.x + (cover_rect.width - dw) * 0.5,
                                    cover_rect.y + (cover_rect.height - dh) * 0.5,
                                ),
                                Size::new(dw, dh),
                            );
                            renderer.draw_image(
                                iced::advanced::image::Image {
                                    handle,
                                    filter_method: iced::widget::image::FilterMethod::Linear,
                                    rotation: iced::Radians(0.0),
                                    opacity: if data.is_completed { 0.55 } else { 1.0 },
                                    snap: true,
                                },
                                fitted,
                            );
                        } else {
                            renderer.fill_text(
                                Text {
                                    content: data.chapter_badge.clone(),
                                    bounds: Size::new(cover_rect.width, 32.0),
                                    size: renderer.default_size() * 1.35,
                                    line_height: LineHeight::default(),
                                    font: renderer.default_font(),
                                    horizontal_alignment: Horizontal::Center,
                                    vertical_alignment: Vertical::Center,
                                    shaping: Shaping::Advanced,
                                    wrapping: Wrapping::None,
                                },
                                Point::new(cover_rect.center_x(), cover_rect.center_y() - 10.0),
                                self.text_primary,
                                clipped_cover,
                            );
                            renderer.fill_text(
                                Text {
                                    content: data.badge.into(),
                                    bounds: Size::new(cover_rect.width, 20.0),
                                    size: renderer.default_size() * 0.72,
                                    line_height: LineHeight::default(),
                                    font: renderer.default_font(),
                                    horizontal_alignment: Horizontal::Center,
                                    vertical_alignment: Vertical::Center,
                                    shaping: Shaping::Advanced,
                                    wrapping: Wrapping::None,
                                },
                                Point::new(cover_rect.center_x(), cover_rect.center_y() + 18.0),
                                self.text_muted,
                                clipped_cover,
                            );
                        }
                    });

                    // Layer 2: Badges, read dimming veil, and bottom progress bar ON TOP of image
                    renderer.with_layer(clipped_cover, |renderer| {
                        if data.is_completed {
                            renderer.fill_quad(
                                Quad {
                                    bounds: cover_rect,
                                    border: Border::default(),
                                    shadow: Shadow::default(),
                                },
                                Background::Color(Color::from_rgba(0.03, 0.04, 0.06, 0.48)),
                            );
                        }

                        // Top-left bold Chapter Number pill (e.g. `#34`, `#10.5`, `V2 · 10.5`)
                        let ch_w = ((data.chapter_badge.chars().count() as f32) * 8.2 + 16.0)
                            .clamp(40.0, 96.0);
                        let ch_rect = Rectangle::new(
                            Point::new(cover_rect.x + 8.0, cover_rect.y + 8.0),
                            Size::new(ch_w, 22.0),
                        );
                        renderer.fill_quad(
                            Quad {
                                bounds: ch_rect,
                                border: Border {
                                    color: Color {
                                        a: 0.72,
                                        ..self.accent_color
                                    },
                                    width: 1.0,
                                    radius: 6.0.into(),
                                },
                                shadow: Shadow {
                                    color: Color::from_rgba(0.0, 0.0, 0.0, 0.45),
                                    offset: Vector::new(0.0, 2.0),
                                    blur_radius: 4.0,
                                },
                            },
                            Background::Color(Color::from_rgba(0.05, 0.06, 0.10, 0.90)),
                        );
                        renderer.fill_text(
                            Text {
                                content: data.chapter_badge.clone(),
                                bounds: Size::new(ch_rect.width, ch_rect.height),
                                size: renderer.default_size() * 0.68,
                                line_height: LineHeight::default(),
                                font: renderer.default_font(),
                                horizontal_alignment: Horizontal::Center,
                                vertical_alignment: Vertical::Center,
                                shaping: Shaping::Advanced,
                                wrapping: Wrapping::None,
                            },
                            Point::new(ch_rect.center_x(), ch_rect.center_y()),
                            Color::WHITE,
                            clipped_cover,
                        );

                        // Top-right Status Pill (`✓ READ` / `ACTIVE` / format)
                        if data.is_completed {
                            let read_rect = Rectangle::new(
                                Point::new(cover_rect.x + cover_rect.width - 66.0, cover_rect.y + 8.0),
                                Size::new(58.0, 22.0),
                            );
                            renderer.fill_quad(
                                Quad {
                                    bounds: read_rect,
                                    border: Border {
                                        color: Color::from_rgba(0.29, 0.87, 0.50, 0.65),
                                        width: 1.0,
                                        radius: 6.0.into(),
                                    },
                                    shadow: Shadow::default(),
                                },
                                Background::Color(Color::from_rgba(0.04, 0.18, 0.10, 0.92)),
                            );
                            renderer.fill_text(
                                Text {
                                    content: "✓ READ".into(),
                                    bounds: Size::new(read_rect.width, read_rect.height),
                                    size: renderer.default_size() * 0.60,
                                    line_height: LineHeight::default(),
                                    font: renderer.default_font(),
                                    horizontal_alignment: Horizontal::Center,
                                    vertical_alignment: Vertical::Center,
                                    shaping: Shaping::Advanced,
                                    wrapping: Wrapping::None,
                                },
                                Point::new(read_rect.center_x(), read_rect.center_y()),
                                Color::from_rgb8(74, 222, 128),
                                clipped_cover,
                            );
                        } else if data.is_active {
                            let cur_rect = Rectangle::new(
                                Point::new(cover_rect.x + cover_rect.width - 68.0, cover_rect.y + 8.0),
                                Size::new(60.0, 22.0),
                            );
                            renderer.fill_quad(
                                Quad {
                                    bounds: cur_rect,
                                    border: Border {
                                        color: Color {
                                            a: 0.85,
                                            ..self.accent_color
                                        },
                                        width: 1.0,
                                        radius: 6.0.into(),
                                    },
                                    shadow: Shadow::default(),
                                },
                                Background::Color(Color::from_rgba(0.10, 0.06, 0.18, 0.92)),
                            );
                            renderer.fill_text(
                                Text {
                                    content: "READING".into(),
                                    bounds: Size::new(cur_rect.width, cur_rect.height),
                                    size: renderer.default_size() * 0.54,
                                    line_height: LineHeight::default(),
                                    font: renderer.default_font(),
                                    horizontal_alignment: Horizontal::Center,
                                    vertical_alignment: Vertical::Center,
                                    shaping: Shaping::Advanced,
                                    wrapping: Wrapping::None,
                                },
                                Point::new(cur_rect.center_x(), cur_rect.center_y()),
                                Color::WHITE,
                                clipped_cover,
                            );
                        }

                        // Progress bar pinned flush along bottom of cover
                        if data.progress_ratio.is_some() || data.is_completed {
                            let bar_h = 4.5;
                            let ratio = if data.is_completed {
                                1.0
                            } else {
                                data.progress_ratio.unwrap_or(0.0).clamp(0.0, 1.0)
                            };
                            let bar_y = cover_rect.y + cover_rect.height - bar_h;
                            renderer.fill_quad(
                                Quad {
                                    bounds: Rectangle::new(
                                        Point::new(cover_rect.x, bar_y),
                                        Size::new(cover_rect.width, bar_h),
                                    ),
                                    border: Border::default(),
                                    shadow: Shadow::default(),
                                },
                                Background::Color(Color::from_rgba(0.0, 0.0, 0.0, 0.55)),
                            );
                            renderer.fill_quad(
                                Quad {
                                    bounds: Rectangle::new(
                                        Point::new(cover_rect.x, bar_y),
                                        Size::new((cover_rect.width * ratio).max(5.0), bar_h),
                                    ),
                                    border: Border::default(),
                                    shadow: Shadow::default(),
                                },
                                Background::Color(if data.is_completed {
                                    Color::from_rgb8(74, 222, 128)
                                } else {
                                    self.accent_color
                                }),
                            );
                        }
                    });
                }

                // Layer 3: Dedicated solid footer strip below cover (high contrast on all themes)
                if let Some(clipped_footer) = footer_rect.intersection(&clip_root) {
                    renderer.with_layer(clipped_footer, |renderer| {
                        renderer.fill_quad(
                            Quad {
                                bounds: Rectangle::new(
                                    Point::new(footer_rect.x, footer_rect.y),
                                    Size::new(footer_rect.width, footer_rect.height),
                                ),
                                border: Border {
                                    color: Color::TRANSPARENT,
                                    width: 0.0,
                                    radius: iced::border::Radius {
                                        top_left: 0.0,
                                        top_right: 0.0,
                                        bottom_right: 10.0,
                                        bottom_left: 10.0,
                                    },
                                },
                                shadow: Shadow::default(),
                            },
                            Background::Color(self.card_bg_color),
                        );

                        // Top divider line
                        renderer.fill_quad(
                            Quad {
                                bounds: Rectangle::new(
                                    Point::new(footer_rect.x, footer_rect.y),
                                    Size::new(footer_rect.width, 1.0),
                                ),
                                border: Border::default(),
                                shadow: Shadow::default(),
                            },
                            Background::Color(self.border_color),
                        );

                        // Title row (RTL/Arabic-safe)
                        renderer.fill_text(
                            Text {
                                content: data.title,
                                bounds: Size::new(footer_rect.width - 16.0, 20.0),
                                size: renderer.default_size() * 0.78,
                                line_height: LineHeight::default(),
                                font: renderer.default_font(),
                                horizontal_alignment: Horizontal::Right,
                                vertical_alignment: Vertical::Center,
                                shaping: Shaping::Advanced,
                                wrapping: Wrapping::None,
                            },
                            Point::new(footer_rect.x + footer_rect.width - 8.0, footer_rect.y + 14.0),
                            if data.is_completed {
                                self.text_muted
                            } else {
                                self.text_primary
                            },
                            clipped_footer,
                        );

                        // Meta row: format badge on left, page/status on right
                        renderer.fill_text(
                            Text {
                                content: data.badge.into(),
                                bounds: Size::new(60.0, 16.0),
                                size: renderer.default_size() * 0.60,
                                line_height: LineHeight::default(),
                                font: renderer.default_font(),
                                horizontal_alignment: Horizontal::Left,
                                vertical_alignment: Vertical::Center,
                                shaping: Shaping::Advanced,
                                wrapping: Wrapping::None,
                            },
                            Point::new(footer_rect.x + 8.0, footer_rect.y + 33.0),
                            data.badge_color,
                            clipped_footer,
                        );

                        let right_meta = if !data.progress_label.is_empty() {
                            data.progress_label
                        } else {
                            data.chapter_badge
                        };
                        renderer.fill_text(
                            Text {
                                content: right_meta,
                                bounds: Size::new(footer_rect.width - 70.0, 16.0),
                                size: renderer.default_size() * 0.62,
                                line_height: LineHeight::default(),
                                font: renderer.default_font(),
                                horizontal_alignment: Horizontal::Right,
                                vertical_alignment: Vertical::Center,
                                shaping: Shaping::Advanced,
                                wrapping: Wrapping::None,
                            },
                            Point::new(footer_rect.x + footer_rect.width - 8.0, footer_rect.y + 33.0),
                            if data.is_completed {
                                Color::from_rgb8(74, 222, 128)
                            } else {
                                self.text_muted
                            },
                            clipped_footer,
                        );
                    });
                }

                // Layer 4: Outer crisp border ring (active accent / hover highlight / subtle frame)
                let (border_col, border_w) = if data.is_active {
                    (self.accent_color, 2.5)
                } else if hovered {
                    (Color::from_rgba(1.0, 1.0, 1.0, 0.72), 1.5)
                } else {
                    (self.border_color, 1.0)
                };
                renderer.fill_quad(
                    Quad {
                        bounds: card_rect,
                        border: Border {
                            color: border_col,
                            width: border_w,
                            radius: 10.0.into(),
                        },
                        shadow: Shadow::default(),
                    },
                    Background::Color(Color::TRANSPARENT),
                );
            }

            // Right-side virtual scrollbar
            if max_s > 0.5 {
                let total_h = max_s + bounds.height as f64;
                let thumb_h = ((bounds.height as f64 * (bounds.height as f64 / total_h)) as f32)
                    .clamp(36.0, bounds.height);
                let travel = (bounds.height - thumb_h).max(0.0);
                let ratio = (self.scroll_y / max_s).clamp(0.0, 1.0) as f32;
                renderer.fill_quad(
                    Quad {
                        bounds: Rectangle::new(
                            Point::new(bounds.x + bounds.width - 7.0, bounds.y + travel * ratio),
                            Size::new(4.5, thumb_h),
                        ),
                        border: Border {
                            color: Color::TRANSPARENT,
                            width: 0.0,
                            radius: 3.0.into(),
                        },
                        shadow: Shadow::default(),
                    },
                    Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.30)),
                );
            }
        });
    }
}

impl<'a> From<VirtualLibraryGrid<'a>> for Element<'a, Message> {
    fn from(grid: VirtualLibraryGrid<'a>) -> Self {
        Element::new(grid)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn metrics_fill_width_with_fixed_card_height_and_accurate_visibility() {
        let m = LibraryGridMetrics::compute(1600.0, 800.0, 104);
        assert!(m.cols >= 6);
        assert_eq!(m.card_h, m.cover_h + CARD_FOOTER_H);
        assert!(m.max_scroll() > 0.0);

        let top_vis = m.visible_item_range(0.0).unwrap();
        assert_eq!(top_vis.0, 0);
        assert!(top_vis.1 < 40);

        let target_y = m.center_scroll_y_for_item(50);
        let mid_vis = m.visible_item_range(target_y).unwrap();
        assert!(mid_vis.0 <= 50 && 50 <= mid_vis.1);
    }
}
