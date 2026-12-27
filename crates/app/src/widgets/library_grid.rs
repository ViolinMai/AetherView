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
use iced::{Background, Border, Color, Element, Event, Length, Point, Rectangle, Shadow, Size, Vector};

pub const GRID_PADDING_X: f32 = 24.0;
pub const GRID_PADDING_Y: f32 = 14.0;
pub const GRID_GAP: f32 = 18.0;
pub const GRID_SCROLLBAR_W: f32 = 10.0;
pub const MIN_CARD_W: f32 = 186.0;
pub const MAX_CARD_W: f32 = 245.0;
pub const CARD_ASPECT_H_OVER_W: f32 = 1.46;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LibraryGridMetrics {
    pub vp_w: f32,
    pub vp_h: f32,
    pub item_count: usize,
    pub cols: usize,
    pub rows: usize,
    pub card_w: f32,
    pub card_h: f32,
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
        let card_h = (card_w * CARD_ASPECT_H_OVER_W).round();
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

/// GPU-virtualized Manga/CBZ/PDF/Folder card grid that only draws cards inside the viewport.
/// Deterministic portrait aspect cards prevent blank stretching regardless of folder size.
pub struct VirtualLibraryGrid<'a> {
    pub item_count: usize,
    pub scroll_y: f64,
    pub tracked: bool,
    pub bg_color: Color,
    pub card_bg_color: Color,
    pub border_color: Color,
    pub accent_color: Color,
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
        renderer.fill_quad(
            Quad {
                bounds,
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
                *viewport,
            );
            return;
        }

        let metrics = LibraryGridMetrics::compute(bounds.width, bounds.height, self.item_count);
        let Some((start, end)) = metrics.visible_item_range(self.scroll_y) else {
            return;
        };
        let max_s = metrics.max_scroll();

        renderer.with_layer(bounds, |renderer| {
            for pos in start..=end {
                let (cx, doc_cy) = metrics.card_origin(pos);
                let cy = bounds.y + (doc_cy - self.scroll_y) as f32;
                let card_rect = Rectangle::new(
                    Point::new(bounds.x + cx, cy),
                    Size::new(metrics.card_w, metrics.card_h),
                );
                if card_rect.y + card_rect.height < bounds.y - 20.0
                    || card_rect.y > bounds.y + bounds.height + 20.0
                {
                    continue;
                }

                let data = (self.card_for)(pos);
                let hovered = cursor.is_over(card_rect);

                // Subtle drop shadow + card container backdrop
                renderer.fill_quad(
                    Quad {
                        bounds: card_rect,
                        border: Border {
                            color: Color::TRANSPARENT,
                            width: 0.0,
                            radius: 11.0.into(),
                        },
                        shadow: Shadow {
                            color: Color::from_rgba(0.0, 0.0, 0.0, if hovered { 0.55 } else { 0.34 }),
                            offset: Vector::new(0.0, if hovered { 8.0 } else { 4.0 }),
                            blur_radius: if hovered { 18.0 } else { 10.0 },
                        },
                    },
                    Background::Color(self.card_bg_color),
                );

                // Clipped cover image inside card bounds
                renderer.with_layer(card_rect, |renderer| {
                    if let Some((tw, th, handle)) = data.cover {
                        let img_asp = (tw.max(1) as f32) / (th.max(1) as f32);
                        let box_asp = card_rect.width / card_rect.height.max(1.0);
                        // Smart cover-fill for portrait covers so thumbnails look full-bleed & bold;
                        // contain for wide landscape spreads so panels aren't brutally cropped.
                        let (dw, dh) = if (0.45..=1.18).contains(&img_asp) {
                            if img_asp > box_asp {
                                (card_rect.height * img_asp, card_rect.height)
                            } else {
                                (card_rect.width, card_rect.width / img_asp)
                            }
                        } else if img_asp > box_asp {
                            (card_rect.width, card_rect.width / img_asp)
                        } else {
                            (card_rect.height * img_asp, card_rect.height)
                        };
                        let fitted = Rectangle::new(
                            Point::new(
                                card_rect.x + (card_rect.width - dw) * 0.5,
                                card_rect.y + (card_rect.height - dh) * 0.5,
                            ),
                            Size::new(dw, dh),
                        );
                        renderer.draw_image(
                            iced::advanced::image::Image {
                                handle,
                                filter_method: iced::widget::image::FilterMethod::Linear,
                                rotation: iced::Radians(0.0),
                                opacity: if data.is_completed { 0.52 } else { 1.0 },
                                snap: true,
                            },
                            fitted,
                        );
                    } else {
                        // Clean centered placeholder while cover is decoding
                        renderer.fill_text(
                            Text {
                                content: data.badge.into(),
                                bounds: Size::new(card_rect.width, 28.0),
                                size: renderer.default_size() * 0.85,
                                line_height: LineHeight::default(),
                                font: renderer.default_font(),
                                horizontal_alignment: Horizontal::Center,
                                vertical_alignment: Vertical::Center,
                                shaping: Shaping::Advanced,
                                wrapping: Wrapping::None,
                            },
                            Point::new(card_rect.center_x(), card_rect.center_y() - 22.0),
                            self.text_muted,
                            card_rect,
                        );
                        renderer.fill_text(
                            Text {
                                content: format!("#{}", data.entry_index + 1),
                                bounds: Size::new(card_rect.width, 24.0),
                                size: renderer.default_size() * 1.1,
                                line_height: LineHeight::default(),
                                font: renderer.default_font(),
                                horizontal_alignment: Horizontal::Center,
                                vertical_alignment: Vertical::Center,
                                shaping: Shaping::Advanced,
                                wrapping: Wrapping::None,
                            },
                            Point::new(card_rect.center_x(), card_rect.center_y() + 4.0),
                            Color { a: 0.45, ..self.text_muted },
                            card_rect,
                        );
                    }

                    // Dimming veil over completed chapters
                    if data.is_completed {
                        renderer.fill_quad(
                            Quad {
                                bounds: card_rect,
                                border: Border::default(),
                                shadow: Shadow::default(),
                            },
                            Background::Color(Color::from_rgba(0.03, 0.04, 0.06, 0.44)),
                        );
                    }

                    // Layered bottom gradient scrim for legible title & progress label
                    let bands: [(f32, f32); 4] = [
                        (76.0, 0.18),
                        (62.0, 0.42),
                        (46.0, 0.68),
                        (30.0, 0.86),
                    ];
                    for (h, alpha) in bands {
                        renderer.fill_quad(
                            Quad {
                                bounds: Rectangle::new(
                                    Point::new(card_rect.x, card_rect.y + card_rect.height - h),
                                    Size::new(card_rect.width, h),
                                ),
                                border: Border::default(),
                                shadow: Shadow::default(),
                            },
                            Background::Color(Color::from_rgba(0.03, 0.04, 0.06, alpha)),
                        );
                    }

                    // Top-left format badge pill
                    let badge_w = if data.badge.len() > 3 { 58.0 } else { 38.0 };
                    let badge_rect = Rectangle::new(
                        Point::new(card_rect.x + 8.0, card_rect.y + 8.0),
                        Size::new(badge_w, 20.0),
                    );
                    renderer.fill_quad(
                        Quad {
                            bounds: badge_rect,
                            border: Border {
                                color: Color { a: 0.45, ..data.badge_color },
                                width: 1.0,
                                radius: 5.0.into(),
                            },
                            shadow: Shadow::default(),
                        },
                        Background::Color(Color::from_rgba(0.06, 0.07, 0.10, 0.82)),
                    );
                    renderer.fill_text(
                        Text {
                            content: data.badge.into(),
                            bounds: Size::new(badge_rect.width, badge_rect.height),
                            size: renderer.default_size() * 0.58,
                            line_height: LineHeight::default(),
                            font: renderer.default_font(),
                            horizontal_alignment: Horizontal::Center,
                            vertical_alignment: Vertical::Center,
                            shaping: Shaping::Advanced,
                            wrapping: Wrapping::None,
                        },
                        Point::new(badge_rect.center_x(), badge_rect.center_y()),
                        data.badge_color,
                        card_rect,
                    );

                    // Top-right READ pill badge for completed chapters
                    if data.is_completed {
                        let read_rect = Rectangle::new(
                            Point::new(card_rect.x + card_rect.width - 62.0, card_rect.y + 8.0),
                            Size::new(54.0, 20.0),
                        );
                        renderer.fill_quad(
                            Quad {
                                bounds: read_rect,
                                border: Border {
                                    color: Color::from_rgba(0.29, 0.87, 0.50, 0.55),
                                    width: 1.0,
                                    radius: 5.0.into(),
                                },
                                shadow: Shadow::default(),
                            },
                            Background::Color(Color::from_rgba(0.05, 0.16, 0.10, 0.88)),
                        );
                        renderer.fill_text(
                            Text {
                                content: "✓ READ".into(),
                                bounds: Size::new(read_rect.width, read_rect.height),
                                size: renderer.default_size() * 0.58,
                                line_height: LineHeight::default(),
                                font: renderer.default_font(),
                                horizontal_alignment: Horizontal::Center,
                                vertical_alignment: Vertical::Center,
                                shaping: Shaping::Advanced,
                                wrapping: Wrapping::None,
                            },
                            Point::new(read_rect.center_x(), read_rect.center_y()),
                            Color::from_rgb8(74, 222, 128),
                            card_rect,
                        );
                    } else if data.is_active {
                        let cur_rect = Rectangle::new(
                            Point::new(card_rect.x + card_rect.width - 64.0, card_rect.y + 8.0),
                            Size::new(56.0, 20.0),
                        );
                        renderer.fill_quad(
                            Quad {
                                bounds: cur_rect,
                                border: Border {
                                    color: Color { a: 0.75, ..self.accent_color },
                                    width: 1.0,
                                    radius: 5.0.into(),
                                },
                                shadow: Shadow::default(),
                            },
                            Background::Color(Color::from_rgba(0.08, 0.06, 0.14, 0.90)),
                        );
                        renderer.fill_text(
                            Text {
                                content: "ACTIVE".into(),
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
                            card_rect,
                        );
                    }

                    // Bottom title & progress subtext
                    let progress_bar_h = if data.progress_ratio.is_some() || data.is_completed {
                        5.0
                    } else {
                        0.0
                    };
                    let title_y = if data.progress_label.is_empty() {
                        card_rect.y + card_rect.height - 20.0 - progress_bar_h
                    } else {
                        card_rect.y + card_rect.height - 32.0 - progress_bar_h
                    };
                    renderer.fill_text(
                        Text {
                            content: data.title,
                            bounds: Size::new(card_rect.width - 20.0, 22.0),
                            size: renderer.default_size() * 0.80,
                            line_height: LineHeight::default(),
                            font: renderer.default_font(),
                            horizontal_alignment: Horizontal::Right,
                            vertical_alignment: Vertical::Center,
                            shaping: Shaping::Advanced,
                            wrapping: Wrapping::None,
                        },
                        Point::new(card_rect.x + card_rect.width - 10.0, title_y),
                        if data.is_completed {
                            Color::from_rgba(0.86, 0.88, 0.92, 0.82)
                        } else {
                            Color::WHITE
                        },
                        card_rect,
                    );

                    if !data.progress_label.is_empty() {
                        renderer.fill_text(
                            Text {
                                content: data.progress_label,
                                bounds: Size::new(card_rect.width - 20.0, 16.0),
                                size: renderer.default_size() * 0.64,
                                line_height: LineHeight::default(),
                                font: renderer.default_font(),
                                horizontal_alignment: Horizontal::Left,
                                vertical_alignment: Vertical::Center,
                                shaping: Shaping::Advanced,
                                wrapping: Wrapping::None,
                            },
                            Point::new(
                                card_rect.x + 10.0,
                                card_rect.y + card_rect.height - 14.0 - progress_bar_h,
                            ),
                            if data.is_completed {
                                Color::from_rgb8(74, 222, 128)
                            } else {
                                Color::from_rgb8(210, 218, 232)
                            },
                            card_rect,
                        );
                    }

                    // Bottom full-width progress bar on active/in-progress/completed chapters
                    if progress_bar_h > 0.0 {
                        let ratio = if data.is_completed {
                            1.0
                        } else {
                            data.progress_ratio.unwrap_or(0.0).clamp(0.0, 1.0)
                        };
                        let bar_y = card_rect.y + card_rect.height - progress_bar_h;
                        renderer.fill_quad(
                            Quad {
                                bounds: Rectangle::new(
                                    Point::new(card_rect.x, bar_y),
                                    Size::new(card_rect.width, progress_bar_h),
                                ),
                                border: Border::default(),
                                shadow: Shadow::default(),
                            },
                            Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.16)),
                        );
                        renderer.fill_quad(
                            Quad {
                                bounds: Rectangle::new(
                                    Point::new(card_rect.x, bar_y),
                                    Size::new((card_rect.width * ratio).max(4.0), progress_bar_h),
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

                // Crisp outer border ring (active accent / hover highlight / subtle frame)
                let (border_col, border_w) = if data.is_active {
                    (self.accent_color, 2.5)
                } else if hovered {
                    (Color::from_rgba(1.0, 1.0, 1.0, 0.65), 1.5)
                } else {
                    (self.border_color, 1.0)
                };
                renderer.fill_quad(
                    Quad {
                        bounds: card_rect,
                        border: Border {
                            color: border_col,
                            width: border_w,
                            radius: 11.0.into(),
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
        assert_eq!(m.card_h, (m.card_w * CARD_ASPECT_H_OVER_W).round());
        assert!(m.max_scroll() > 0.0);

        let top_vis = m.visible_item_range(0.0).unwrap();
        assert_eq!(top_vis.0, 0);
        assert!(top_vis.1 < 40);

        let target_y = m.center_scroll_y_for_item(50);
        let mid_vis = m.visible_item_range(target_y).unwrap();
        assert!(mid_vis.0 <= 50 && 50 <= mid_vis.1);
    }
}
