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
use iced::{Background, Border, Color, Element, Event, Length, Point, Rectangle, Size};

const ITEM_HEIGHT: f32 = 148.0;
const ITEM_GAP: f32 = 6.0;
const SCROLLBAR_W: f32 = 8.0;

#[derive(Default)]
struct ThumbListState {
    is_scrubbing: bool,
    last_reported: (usize, usize),
}

/// O(1) virtualized thumbnail list widget capable of smoothly browsing 300,000+ pages
/// or 50,000+ images while drawing only the ~6–10 visible cards on screen.
pub struct VirtualThumbList<'a> {
    pub item_count: usize,
    pub active_index: usize,
    pub scroll_ratio: f64,
    pub accent_color: Color,
    pub card_color: Color,
    pub card_hover_color: Color,
    pub text_color: Color,
    pub thumb_for: Box<dyn Fn(usize) -> Option<(u32, u32, ImageHandle)> + 'a>,
    pub label_for: Box<dyn Fn(usize) -> String + 'a>,
}

impl<'a> VirtualThumbList<'a> {
    fn stride() -> f64 {
        (ITEM_HEIGHT + ITEM_GAP) as f64
    }

    fn max_scroll(&self, vp_h: f32) -> f64 {
        let total = (self.item_count as f64) * Self::stride() + ITEM_GAP as f64;
        (total - vp_h.max(1.0) as f64).max(0.0)
    }

    fn visible_range(&self, vp_h: f32) -> (usize, usize) {
        if self.item_count == 0 {
            return (0, 0);
        }
        let max_s = self.max_scroll(vp_h);
        let scroll_y = self.scroll_ratio.clamp(0.0, 1.0) * max_s;
        let stride = Self::stride();
        let first = (scroll_y / stride).floor() as usize;
        let visible_count = ((vp_h as f64) / stride).ceil() as usize + 2;
        let last = (first + visible_count).min(self.item_count - 1);
        (first.min(last), last)
    }
}

impl<'a, Theme, Renderer> Widget<Message, Theme, Renderer> for VirtualThumbList<'a>
where
    Renderer: renderer::Renderer + ImageRenderer<Handle = ImageHandle> + TextRenderer,
{
    fn tag(&self) -> widget::tree::Tag {
        widget::tree::Tag::of::<ThumbListState>()
    }

    fn state(&self) -> widget::tree::State {
        widget::tree::State::new(ThumbListState::default())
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
        let state = tree.state.downcast_mut::<ThumbListState>();
        let range = self.visible_range(bounds.height);
        if self.item_count > 0 && range != state.last_reported {
            state.last_reported = range;
            shell.publish(Message::SidebarVisibleRange {
                start: range.0,
                end: range.1,
            });
        }

        if self.item_count == 0 {
            return iced::event::Status::Ignored;
        }

        let max_s = self.max_scroll(bounds.height);
        let stride = Self::stride();

        match event {
            Event::Mouse(mouse::Event::WheelScrolled { delta }) => {
                if cursor.is_over(bounds) && max_s > 0.5 {
                    let dy = match delta {
                        ScrollDelta::Lines { y, .. } => -y * 90.0,
                        ScrollDelta::Pixels { y, .. } => -y,
                    };
                    let next_y = (self.scroll_ratio * max_s + dy as f64).clamp(0.0, max_s);
                    shell.publish(Message::SidebarScrollToRatio(next_y / max_s));
                    return iced::event::Status::Captured;
                }
            }
            Event::Mouse(mouse::Event::ButtonPressed(Button::Left)) => {
                if let Some(pos) = cursor.position_over(bounds) {
                    if max_s > 0.5 && pos.x >= bounds.x + bounds.width - SCROLLBAR_W - 4.0 {
                        state.is_scrubbing = true;
                        let r = ((pos.y - bounds.y) / bounds.height.max(1.0)).clamp(0.0, 1.0) as f64;
                        shell.publish(Message::SidebarScrollToRatio(r));
                        return iced::event::Status::Captured;
                    }
                    let scroll_y = self.scroll_ratio * max_s;
                    let clicked_y = scroll_y + (pos.y - bounds.y) as f64;
                    let idx = (clicked_y / stride).floor() as usize;
                    if idx < self.item_count {
                        shell.publish(Message::SelectIndex(idx));
                        return iced::event::Status::Captured;
                    }
                }
            }
            Event::Mouse(mouse::Event::CursorMoved { position }) => {
                if state.is_scrubbing {
                    let r = ((position.y - bounds.y) / bounds.height.max(1.0)).clamp(0.0, 1.0) as f64;
                    shell.publish(Message::SidebarScrollToRatio(r));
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
        let state = tree.state.downcast_ref::<ThumbListState>();
        if state.is_scrubbing {
            return mouse::Interaction::Grabbing;
        }
        if cursor.is_over(layout.bounds()) && self.item_count > 0 {
            return mouse::Interaction::Pointer;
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
        if self.item_count == 0 {
            return;
        }

        let max_s = self.max_scroll(bounds.height);
        let scroll_y = self.scroll_ratio.clamp(0.0, 1.0) * max_s;
        let stride = Self::stride();
        let (first, last) = self.visible_range(bounds.height);
        let card_w = (bounds.width - SCROLLBAR_W - 6.0).max(60.0);

        renderer.with_layer(bounds, |renderer| {
            for idx in first..=last {
                let top_y = bounds.y + (idx as f64 * stride - scroll_y) as f32;
                let card = Rectangle::new(
                    Point::new(bounds.x + 2.0, top_y),
                    Size::new(card_w, ITEM_HEIGHT),
                );
                let active = idx == self.active_index;
                let hovered = cursor.is_over(card);

                renderer.fill_quad(
                    Quad {
                        bounds: card,
                        border: Border {
                            color: if active {
                                self.accent_color
                            } else if hovered {
                                Color::from_rgba(1.0, 1.0, 1.0, 0.22)
                            } else {
                                Color::from_rgba(0.5, 0.55, 0.65, 0.22)
                            },
                            width: if active { 1.5 } else { 1.0 },
                            radius: 7.0.into(),
                        },
                        shadow: Default::default(),
                    },
                    Background::Color(if active {
                        Color {
                            a: 0.26,
                            ..self.accent_color
                        }
                    } else if hovered {
                        self.card_hover_color
                    } else {
                        self.card_color
                    }),
                );

                let thumb_box = Rectangle::new(
                    Point::new(card.x + 8.0, card.y + 8.0),
                    Size::new(card.width - 16.0, ITEM_HEIGHT - 34.0),
                );

                if let Some((tw, th, handle)) = (self.thumb_for)(idx) {
                    let asp = (tw.max(1) as f32) / (th.max(1) as f32);
                    let box_asp = thumb_box.width / thumb_box.height.max(1.0);
                    let (dw, dh) = if asp > box_asp {
                        (thumb_box.width, thumb_box.width / asp)
                    } else {
                        (thumb_box.height * asp, thumb_box.height)
                    };
                    let fitted = Rectangle::new(
                        Point::new(
                            thumb_box.x + (thumb_box.width - dw) * 0.5,
                            thumb_box.y + (thumb_box.height - dh) * 0.5,
                        ),
                        Size::new(dw, dh),
                    );
                    renderer.draw_image(
                        iced::advanced::image::Image {
                            handle,
                            filter_method: iced::widget::image::FilterMethod::Linear,
                            rotation: iced::Radians(0.0),
                            opacity: 1.0,
                            snap: true,
                        },
                        fitted,
                    );
                } else {
                    renderer.fill_quad(
                        Quad {
                            bounds: thumb_box,
                            border: Border {
                                color: Color::TRANSPARENT,
                                width: 0.0,
                                radius: 4.0.into(),
                            },
                            shadow: Default::default(),
                        },
                        Background::Color(Color::from_rgb8(17, 19, 24)),
                    );
                    renderer.fill_text(
                        Text {
                            content: format!("{}", idx + 1),
                            bounds: Size::new(thumb_box.width, thumb_box.height),
                            size: renderer.default_size() * 0.9,
                            line_height: LineHeight::default(),
                            font: renderer.default_font(),
                            horizontal_alignment: Horizontal::Center,
                            vertical_alignment: Vertical::Center,
                            shaping: Shaping::Advanced,
                            wrapping: Wrapping::None,
                        },
                        Point::new(thumb_box.center_x(), thumb_box.center_y()),
                        Color::from_rgb8(92, 102, 122),
                        *viewport,
                    );
                }

                let label = (self.label_for)(idx);
                renderer.fill_text(
                    Text {
                        content: label,
                        bounds: Size::new(card.width - 12.0, 20.0),
                        size: renderer.default_size() * 0.68,
                        line_height: LineHeight::default(),
                        font: renderer.default_font(),
                        horizontal_alignment: Horizontal::Center,
                        vertical_alignment: Vertical::Center,
                        shaping: Shaping::Advanced,
                        wrapping: Wrapping::None,
                    },
                    Point::new(card.center_x(), card.y + ITEM_HEIGHT - 13.0),
                    if active {
                        self.accent_color
                    } else {
                        self.text_color
                    },
                    *viewport,
                );
            }

            if max_s > 0.5 {
                let total_h = max_s + bounds.height as f64;
                let thumb_h = ((bounds.height as f64 * (bounds.height as f64 / total_h)) as f32)
                    .clamp(28.0, bounds.height);
                let travel = (bounds.height - thumb_h).max(0.0);
                let thumb = Rectangle::new(
                    Point::new(
                        bounds.x + bounds.width - SCROLLBAR_W,
                        bounds.y + travel * self.scroll_ratio.clamp(0.0, 1.0) as f32,
                    ),
                    Size::new(5.0, thumb_h),
                );
                renderer.fill_quad(
                    Quad {
                        bounds: thumb,
                        border: Border {
                            color: Color::TRANSPARENT,
                            width: 0.0,
                            radius: 3.0.into(),
                        },
                        shadow: Default::default(),
                    },
                    Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.28)),
                );
            }
        });
    }
}

impl<'a> From<VirtualThumbList<'a>> for Element<'a, Message> {
    fn from(list: VirtualThumbList<'a>) -> Self {
        Element::new(list)
    }
}
