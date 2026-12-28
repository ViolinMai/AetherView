use crate::app::messages::Message;
use iced::advanced::image::Renderer as ImageRenderer;
use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer::{self, Quad};
use iced::advanced::text::Renderer as TextRenderer;
use iced::advanced::widget::{self, Widget};
use iced::advanced::{Clipboard, Shell, Text};
use iced::alignment::{Horizontal, Vertical};
use iced::keyboard;
use iced::mouse::{self, Button, Cursor, ScrollDelta};
use iced::widget::image::Handle as ImageHandle;
use iced::widget::text::{LineHeight, Shaping, Wrapping};
use iced::{Background, Border, Color, Element, Event, Length, Point, Rectangle, Shadow, Size};
use std::collections::HashSet;

pub const GRID_PADDING_X: f32 = 34.0;
pub const GRID_PADDING_Y: f32 = 12.0;
pub const GRID_GAP: f32 = 26.0;
pub const GRID_SCROLLBAR_W: f32 = 8.0;
pub const MIN_CARD_W: f32 = 256.0;
pub const MAX_CARD_W: f32 = 340.0;
pub const COVER_ASPECT_H_OVER_W: f32 = 1.40;
pub const CARD_FOOTER_H: f32 = 66.0;
pub const CARD_RADIUS: f32 = 12.0;
pub const MORE_BTN_W: f32 = 34.0;
pub const MORE_BTN_H: f32 = 28.0;

#[inline]
fn shaping_for(s: &str) -> Shaping {
    if s.is_ascii() {
        Shaping::Basic
    } else {
        Shaping::Advanced
    }
}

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

        let max_cols = if avail_w > 1850.0 { 5usize } else { 4usize };
        let cols = ((avail_w + GRID_GAP) / (MIN_CARD_W + GRID_GAP))
            .floor()
            .max(1.0) as usize;
        let cols = cols.min(max_cols);
        let raw_card_w = (avail_w - GRID_GAP * (cols.saturating_sub(1) as f32)) / cols as f32;
        let card_w = raw_card_w.clamp(MIN_CARD_W, MAX_CARD_W).round();
        let cover_h = (card_w * COVER_ASPECT_H_OVER_W).round();
        let card_h = cover_h + CARD_FOOTER_H;
        let grid_left = GRID_PADDING_X;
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

    pub fn more_button_rect(&self, card_rect: Rectangle) -> Rectangle {
        let cover_bottom = card_rect.y + self.cover_h;
        Rectangle::new(
            Point::new(
                card_rect.x + card_rect.width - MORE_BTN_W,
                cover_bottom + 30.0,
            ),
            Size::new(MORE_BTN_W, MORE_BTN_H),
        )
    }

    pub fn card_rect_for_pos(&self, bounds: Rectangle, item_pos: usize, scroll_y: f64) -> Rectangle {
        let (cx, doc_cy) = self.card_origin(item_pos);
        let cy = bounds.y + (doc_cy - scroll_y) as f32;
        Rectangle::new(
            Point::new(bounds.x + cx, cy),
            Size::new(self.card_w, self.card_h),
        )
    }

    pub fn hit_test(&self, pos: Point, bounds: Rectangle, scroll_y: f64) -> Option<usize> {
        if self.item_count == 0 {
            return None;
        }
        if pos.x >= bounds.x + bounds.width - GRID_SCROLLBAR_W - 6.0 {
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
    pub cover: Option<(u32, u32, ImageHandle)>,
    pub is_active: bool,
    pub is_completed: bool,
    pub is_new: bool,
    pub is_favorite: bool,
    pub progress_ratio: Option<f32>,
    pub meta_line: String,
}

#[derive(Default)]
struct GridState {
    is_scrubbing: bool,
    modifiers: keyboard::Modifiers,
    last_bounds: (u32, u32),
    last_visible: Option<(usize, usize)>,
}

/// 1:1 Panels-style floating borderless Manga/CBZ/PDF chapter grid directly on OLED `#000000`.
/// Full-item gray hover, Shift/Ctrl multi-selection, right-click context menu, NEW & ★ badges.
pub struct VirtualLibraryGrid<'a> {
    pub item_count: usize,
    pub scroll_y: f64,
    pub tracked: bool,
    pub select_mode: bool,
    pub selected: &'a HashSet<usize>,
    pub bg_color: Color,
    pub card_bg_color: Color,
    pub accent_color: Color,
    pub text_primary: Color,
    pub text_muted: Color,
    pub font_bold: iced::Font,
    pub font_regular: iced::Font,
    pub card_for: Box<dyn Fn(usize) -> LibraryCardData + 'a>,
}

impl<'a, Theme, Renderer> Widget<Message, Theme, Renderer> for VirtualLibraryGrid<'a>
where
    Renderer: renderer::Renderer + ImageRenderer<Handle = ImageHandle> + TextRenderer<Font = iced::Font>,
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
            Event::Keyboard(keyboard::Event::ModifiersChanged(m)) => {
                state.modifiers = m;
            }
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
                    if max_s > 0.5 && pos.x >= bounds.x + bounds.width - GRID_SCROLLBAR_W - 8.0 {
                        state.is_scrubbing = true;
                        let ratio =
                            ((pos.y - bounds.y) / bounds.height.max(1.0)).clamp(0.0, 1.0) as f64;
                        shell.publish(Message::LibraryScrollToY(ratio * max_s));
                        return iced::event::Status::Captured;
                    }
                    if let Some(item_pos) = metrics.hit_test(pos, bounds, self.scroll_y) {
                        let card = (self.card_for)(item_pos);
                        let card_rect = metrics.card_rect_for_pos(bounds, item_pos, self.scroll_y);
                        let more_rect = metrics.more_button_rect(card_rect);
                        if !self.select_mode && more_rect.contains(pos) {
                            shell.publish(Message::OpenChapterContextMenu {
                                entry_index: card.entry_index,
                                shift: false,
                                x: more_rect.x,
                                y: more_rect.y + more_rect.height + 4.0,
                            });
                            return iced::event::Status::Captured;
                        }
                        if self.select_mode || state.modifiers.command() || state.modifiers.shift() {
                            shell.publish(Message::LibrarySelectItem {
                                entry_index: card.entry_index,
                                ctrl: state.modifiers.command() || self.select_mode,
                                shift: state.modifiers.shift(),
                            });
                        } else {
                            shell.publish(Message::OpenLibraryItem(card.entry_index));
                        }
                        return iced::event::Status::Captured;
                    }
                }
            }
            Event::Mouse(mouse::Event::ButtonPressed(Button::Right)) => {
                if let Some(pos) = cursor.position_over(bounds) {
                    if let Some(item_pos) = metrics.hit_test(pos, bounds, self.scroll_y) {
                        let card = (self.card_for)(item_pos);
                        if self.select_mode {
                            if state.modifiers.shift() {
                                shell.publish(Message::LibrarySelectItem {
                                    entry_index: card.entry_index,
                                    ctrl: true,
                                    shift: true,
                                });
                                return iced::event::Status::Captured;
                            }
                            return iced::event::Status::Captured;
                        }
                        shell.publish(Message::OpenChapterContextMenu {
                            entry_index: card.entry_index,
                            shift: state.modifiers.shift(),
                            x: pos.x,
                            y: pos.y,
                        });
                        return iced::event::Status::Captured;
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
                && pos.x >= bounds.x + bounds.width - GRID_SCROLLBAR_W - 8.0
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
                    size: iced::Pixels(14.0),
                    line_height: LineHeight::default(),
                    font: renderer.default_font(),
                    horizontal_alignment: Horizontal::Center,
                    vertical_alignment: Vertical::Center,
                    shaping: Shaping::Basic,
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
        let font_bold = self.font_bold;
        let font_regular = self.font_regular;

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
                let item_frame = Rectangle::new(
                    Point::new(card_rect.x - 6.0, card_rect.y - 6.0),
                    Size::new(card_rect.width + 12.0, card_rect.height + 10.0),
                );

                let data = (self.card_for)(pos);
                let hovered = cursor.is_over(clipped_card);
                let is_selected = self.selected.contains(&data.entry_index);

                // Full-item sleek gray hover or accent selection backdrop (covers image + text!)
                if is_selected {
                    renderer.fill_quad(
                        Quad {
                            bounds: item_frame,
                            border: Border {
                                color: self.accent_color,
                                width: 1.5,
                                radius: 14.0.into(),
                            },
                            shadow: Shadow::default(),
                        },
                        Background::Color(Color {
                            a: 0.22,
                            ..self.accent_color
                        }),
                    );
                } else if hovered {
                    renderer.fill_quad(
                        Quad {
                            bounds: item_frame,
                            border: Border {
                                color: Color::TRANSPARENT,
                                width: 0.0,
                                radius: 14.0.into(),
                            },
                            shadow: Shadow::default(),
                        },
                        Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.065)),
                    );
                }

                // Floating cover art directly on #000000 — NO card box, NO outer border!
                if let Some((_tw, _th, handle)) = data.cover {
                    renderer.draw_image(
                        iced::advanced::image::Image {
                            handle,
                            filter_method: iced::widget::image::FilterMethod::Linear,
                            rotation: iced::Radians(0.0),
                            opacity: if data.is_completed { 0.34 } else { 1.0 },
                            snap: false,
                        },
                        cover_rect,
                    );
                } else {
                    renderer.fill_quad(
                        Quad {
                            bounds: cover_rect,
                            border: Border {
                                color: Color::TRANSPARENT,
                                width: 0.0,
                                radius: CARD_RADIUS.into(),
                            },
                            shadow: Shadow::default(),
                        },
                        Background::Color(self.card_bg_color),
                    );
                    renderer.fill_text(
                        Text {
                            content: data.chapter_badge.clone(),
                            bounds: Size::new(cover_rect.width, 32.0),
                            size: iced::Pixels(20.0),
                            line_height: LineHeight::default(),
                            font: font_bold,
                            horizontal_alignment: Horizontal::Center,
                            vertical_alignment: Vertical::Center,
                            shaping: shaping_for(&data.chapter_badge),
                            wrapping: Wrapping::None,
                        },
                        Point::new(cover_rect.center_x(), cover_rect.center_y() - 8.0),
                        self.text_primary,
                        clip_root,
                    );
                    renderer.fill_text(
                        Text {
                            content: data.badge.into(),
                            bounds: Size::new(cover_rect.width, 20.0),
                            size: iced::Pixels(11.0),
                            line_height: LineHeight::default(),
                            font: font_regular,
                            horizontal_alignment: Horizontal::Center,
                            vertical_alignment: Vertical::Center,
                            shaping: Shaping::Basic,
                            wrapping: Wrapping::None,
                        },
                        Point::new(cover_rect.center_x(), cover_rect.center_y() + 18.0),
                        self.text_muted,
                        clip_root,
                    );
                }

                // Completed dimming veil + UN-DIMMED high-contrast emerald checkmark badge
                if data.is_completed {
                    renderer.fill_quad(
                        Quad {
                            bounds: cover_rect,
                            border: Border {
                                color: Color::TRANSPARENT,
                                width: 0.0,
                                radius: CARD_RADIUS.into(),
                            },
                            shadow: Shadow::default(),
                        },
                        Background::Color(Color::from_rgba(0.0, 0.0, 0.0, 0.42)),
                    );

                    let check_sz = 30.0;
                    let check_rect = Rectangle::new(
                        Point::new(
                            cover_rect.x + cover_rect.width - check_sz - 10.0,
                            cover_rect.y + cover_rect.height - check_sz - 10.0,
                        ),
                        Size::new(check_sz, check_sz),
                    );
                    // Crisp dark outer ring so the checkmark pops off even bright covers
                    renderer.fill_quad(
                        Quad {
                            bounds: Rectangle::new(
                                Point::new(check_rect.x - 2.0, check_rect.y - 2.0),
                                Size::new(check_sz + 4.0, check_sz + 4.0),
                            ),
                            border: Border {
                                color: Color::TRANSPARENT,
                                width: 0.0,
                                radius: ((check_sz + 4.0) * 0.5).into(),
                            },
                            shadow: Shadow::default(),
                        },
                        Background::Color(Color::from_rgb8(14, 14, 16)),
                    );
                    renderer.fill_quad(
                        Quad {
                            bounds: check_rect,
                            border: Border {
                                color: Color::TRANSPARENT,
                                width: 0.0,
                                radius: (check_sz * 0.5).into(),
                            },
                            shadow: Shadow::default(),
                        },
                        Background::Color(Color::from_rgb8(48, 209, 88)),
                    );
                    renderer.fill_text(
                        Text {
                            content: "✓".into(),
                            bounds: Size::new(check_sz, check_sz),
                            size: iced::Pixels(16.0),
                            line_height: LineHeight::default(),
                            font: font_bold,
                            horizontal_alignment: Horizontal::Center,
                            vertical_alignment: Vertical::Center,
                            shaping: Shaping::Advanced,
                            wrapping: Wrapping::None,
                        },
                        Point::new(check_rect.center_x(), check_rect.center_y()),
                        Color::WHITE,
                        clip_root,
                    );
                } else if let Some(ratio) = data.progress_ratio {
                    // Sleek 3px progress bar along bottom edge for in-progress chapters
                    let bar_pad = 10.0;
                    let bar_w = (cover_rect.width - bar_pad * 2.0).max(20.0);
                    let bar_h = 3.0;
                    let bar_x = cover_rect.x + bar_pad;
                    let bar_y = cover_rect.y + cover_rect.height - 10.0 - bar_h;
                    renderer.fill_quad(
                        Quad {
                            bounds: Rectangle::new(Point::new(bar_x, bar_y), Size::new(bar_w, bar_h)),
                            border: Border {
                                radius: 2.0.into(),
                                ..Default::default()
                            },
                            shadow: Shadow::default(),
                        },
                        Background::Color(Color::from_rgba(0.0, 0.0, 0.0, 0.55)),
                    );
                    renderer.fill_quad(
                        Quad {
                            bounds: Rectangle::new(
                                Point::new(bar_x, bar_y),
                                Size::new((bar_w * ratio.clamp(0.0, 1.0)).max(6.0), bar_h),
                            ),
                            border: Border {
                                radius: 2.0.into(),
                                ..Default::default()
                            },
                            shadow: Shadow::default(),
                        },
                        Background::Color(self.accent_color),
                    );
                }

                // Small NEW badge (top-left) for chapters added in last 7 days
                if data.is_new && !data.is_completed {
                    let badge_rect = Rectangle::new(
                        Point::new(cover_rect.x + 8.0, cover_rect.y + 8.0),
                        Size::new(38.0, 18.0),
                    );
                    renderer.fill_quad(
                        Quad {
                            bounds: badge_rect,
                            border: Border {
                                color: Color::TRANSPARENT,
                                width: 0.0,
                                radius: 6.0.into(),
                            },
                            shadow: Shadow::default(),
                        },
                        Background::Color(self.accent_color),
                    );
                    renderer.fill_text(
                        Text {
                            content: "NEW".into(),
                            bounds: Size::new(badge_rect.width, badge_rect.height),
                            size: iced::Pixels(10.0),
                            line_height: LineHeight::default(),
                            font: font_bold,
                            horizontal_alignment: Horizontal::Center,
                            vertical_alignment: Vertical::Center,
                            shaping: Shaping::Basic,
                            wrapping: Wrapping::None,
                        },
                        Point::new(badge_rect.center_x(), badge_rect.center_y()),
                        Color::WHITE,
                        clip_root,
                    );
                }

                // Small Favorite star indicator (top-right)
                if data.is_favorite {
                    let star_rect = Rectangle::new(
                        Point::new(cover_rect.x + cover_rect.width - 28.0, cover_rect.y + 8.0),
                        Size::new(20.0, 20.0),
                    );
                    renderer.fill_quad(
                        Quad {
                            bounds: star_rect,
                            border: Border {
                                radius: 10.0.into(),
                                ..Default::default()
                            },
                            shadow: Shadow::default(),
                        },
                        Background::Color(Color::from_rgba(0.0, 0.0, 0.0, 0.65)),
                    );
                    renderer.fill_text(
                        Text {
                            content: "★".into(),
                            bounds: Size::new(20.0, 20.0),
                            size: iced::Pixels(12.0),
                            line_height: LineHeight::default(),
                            font: font_bold,
                            horizontal_alignment: Horizontal::Center,
                            vertical_alignment: Vertical::Center,
                            shaping: Shaping::Advanced,
                            wrapping: Wrapping::None,
                        },
                        Point::new(star_rect.center_x(), star_rect.center_y()),
                        Color::from_rgb8(255, 214, 10),
                        clip_root,
                    );
                }

                // Selection circular indicator (bottom-left) when Select mode is active
                if self.select_mode {
                    let sel_sz = 22.0;
                    let sel_rect = Rectangle::new(
                        Point::new(
                            cover_rect.x + 10.0,
                            cover_rect.y + cover_rect.height - sel_sz - 10.0,
                        ),
                        Size::new(sel_sz, sel_sz),
                    );
                    if is_selected {
                        renderer.fill_quad(
                            Quad {
                                bounds: sel_rect,
                                border: Border {
                                    color: Color::WHITE,
                                    width: 1.5,
                                    radius: (sel_sz * 0.5).into(),
                                },
                                shadow: Shadow::default(),
                            },
                            Background::Color(self.accent_color),
                        );
                        renderer.fill_text(
                            Text {
                                content: "✓".into(),
                                bounds: Size::new(sel_sz, sel_sz),
                                size: iced::Pixels(12.0),
                                line_height: LineHeight::default(),
                                font: font_bold,
                                horizontal_alignment: Horizontal::Center,
                                vertical_alignment: Vertical::Center,
                                shaping: Shaping::Advanced,
                                wrapping: Wrapping::None,
                            },
                            Point::new(sel_rect.center_x(), sel_rect.center_y()),
                            Color::WHITE,
                            clip_root,
                        );
                    } else {
                        renderer.fill_quad(
                            Quad {
                                bounds: sel_rect,
                                border: Border {
                                    color: Color::from_rgba(1.0, 1.0, 1.0, 0.72),
                                    width: 1.5,
                                    radius: (sel_sz * 0.5).into(),
                                },
                                shadow: Shadow::default(),
                            },
                            Background::Color(Color::from_rgba(0.0, 0.0, 0.0, 0.45)),
                        );
                    }
                }

                // Clean floating text directly below cover (strict LTR base direction so Arabic titles align left!)
                let text_top = cover_rect.y + cover_rect.height + 10.0;
                let ltr_title = crate::ui::force_ltr_str(&data.title);
                let title_shaping = shaping_for(&ltr_title);
                renderer.fill_text(
                    Text {
                        content: ltr_title,
                        bounds: Size::new(cover_rect.width, 24.0),
                        size: iced::Pixels(17.5),
                        line_height: LineHeight::default(),
                        font: font_bold,
                        horizontal_alignment: Horizontal::Left,
                        vertical_alignment: Vertical::Center,
                        shaping: title_shaping,
                        wrapping: Wrapping::None,
                    },
                    Point::new(cover_rect.x, text_top + 11.0),
                    if data.is_completed {
                        self.text_muted
                    } else if data.is_active {
                        self.accent_color
                    } else {
                        self.text_primary
                    },
                    clip_root,
                );

                let more_rect = metrics.more_button_rect(card_rect);
                let meta_w = (cover_rect.width - if self.select_mode { 0.0 } else { MORE_BTN_W + 4.0 }).max(40.0);
                let ltr_meta = crate::ui::force_ltr_str(&data.meta_line);
                let meta_shaping = shaping_for(&ltr_meta);
                renderer.fill_text(
                    Text {
                        content: ltr_meta,
                        bounds: Size::new(meta_w, 22.0),
                        size: iced::Pixels(14.0),
                        line_height: LineHeight::default(),
                        font: font_regular,
                        horizontal_alignment: Horizontal::Left,
                        vertical_alignment: Vertical::Center,
                        shaping: meta_shaping,
                        wrapping: Wrapping::None,
                    },
                    Point::new(cover_rect.x, text_top + 36.0),
                    if data.is_completed {
                        Color::from_rgb8(48, 209, 88)
                    } else {
                        self.text_muted
                    },
                    clip_root,
                );

                if !self.select_mode {
                    let more_hovered = cursor.is_over(more_rect);
                    if more_hovered {
                        renderer.fill_quad(
                            Quad {
                                bounds: more_rect,
                                border: Border {
                                    radius: 7.0.into(),
                                    ..Default::default()
                                },
                                shadow: Shadow::default(),
                            },
                            Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.14)),
                        );
                    }
                    renderer.fill_text(
                        Text {
                            content: "⋯".into(),
                            bounds: Size::new(more_rect.width, more_rect.height),
                            size: iced::Pixels(20.0),
                            line_height: LineHeight::default(),
                            font: font_bold,
                            horizontal_alignment: Horizontal::Center,
                            vertical_alignment: Vertical::Center,
                            shaping: Shaping::Advanced,
                            wrapping: Wrapping::None,
                        },
                        Point::new(more_rect.center_x(), more_rect.center_y() - 1.0),
                        if more_hovered {
                            self.text_primary
                        } else {
                            self.text_muted
                        },
                        clip_root,
                    );
                }
            }

            // Minimal right-side scrollbar
            if max_s > 0.5 {
                let total_h = max_s + bounds.height as f64;
                let thumb_h = ((bounds.height as f64 * (bounds.height as f64 / total_h)) as f32)
                    .clamp(36.0, bounds.height);
                let travel = (bounds.height - thumb_h).max(0.0);
                let ratio = (self.scroll_y / max_s).clamp(0.0, 1.0) as f32;
                renderer.fill_quad(
                    Quad {
                        bounds: Rectangle::new(
                            Point::new(bounds.x + bounds.width - 6.0, bounds.y + travel * ratio),
                            Size::new(3.5, thumb_h),
                        ),
                        border: Border {
                            color: Color::TRANSPARENT,
                            width: 0.0,
                            radius: 2.0.into(),
                        },
                        shadow: Shadow::default(),
                    },
                    Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.24)),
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
        assert_eq!(m.cols, 4);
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
