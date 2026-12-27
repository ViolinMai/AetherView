use crate::app::messages::Message;
use crate::theme::hsv_to_rgb;
use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer::{self, Quad};
use iced::advanced::widget::{self, Widget};
use iced::advanced::{Clipboard, Shell};
use iced::mouse::{self, Button, Cursor};
use iced::{Background, Border, Color, Element, Event, Length, Point, Rectangle, Size};

const SV_HEIGHT: f32 = 148.0;
const BAR_GAP: f32 = 10.0;
const HUE_HEIGHT: f32 = 22.0;
const SV_COLS: usize = 24;
const SV_ROWS: usize = 18;
const HUE_STEPS: usize = 36;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum DragTarget {
    #[default]
    None,
    SvPlane,
    HueBar,
}

#[derive(Default)]
struct PickerState {
    dragging: DragTarget,
}

/// Interactive GPU-drawn 2D HSV Color Picker (Saturation × Value plane + Rainbow Hue bar).
pub struct ColorPicker {
    pub hue: f32,
    pub sat: f32,
    pub val: f32,
}

impl ColorPicker {
    fn sv_rect(bounds: Rectangle) -> Rectangle {
        Rectangle::new(bounds.position(), Size::new(bounds.width, SV_HEIGHT))
    }

    fn hue_rect(bounds: Rectangle) -> Rectangle {
        Rectangle::new(
            Point::new(bounds.x, bounds.y + SV_HEIGHT + BAR_GAP),
            Size::new(bounds.width, HUE_HEIGHT),
        )
    }

    fn publish_sv(&self, pos: Point, sv: Rectangle, shell: &mut Shell<'_, Message>) {
        let s = ((pos.x - sv.x) / sv.width.max(1.0)).clamp(0.0, 1.0);
        let v = (1.0 - (pos.y - sv.y) / sv.height.max(1.0)).clamp(0.0, 1.0);
        shell.publish(Message::SetAccentHsv {
            h: self.hue,
            s,
            v,
        });
    }

    fn publish_hue(&self, pos: Point, hr: Rectangle, shell: &mut Shell<'_, Message>) {
        let h = (((pos.x - hr.x) / hr.width.max(1.0)).clamp(0.0, 0.999)) * 360.0;
        shell.publish(Message::SetAccentHsv {
            h,
            s: self.sat,
            v: self.val,
        });
    }
}

impl<Theme, Renderer> Widget<Message, Theme, Renderer> for ColorPicker
where
    Renderer: renderer::Renderer,
{
    fn tag(&self) -> widget::tree::Tag {
        widget::tree::Tag::of::<PickerState>()
    }

    fn state(&self) -> widget::tree::State {
        widget::tree::State::new(PickerState::default())
    }

    fn size(&self) -> Size<Length> {
        Size {
            width: Length::Fill,
            height: Length::Fixed(SV_HEIGHT + BAR_GAP + HUE_HEIGHT),
        }
    }

    fn layout(
        &self,
        _tree: &mut widget::Tree,
        _renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        layout::Node::new(Size::new(
            limits.max().width,
            SV_HEIGHT + BAR_GAP + HUE_HEIGHT,
        ))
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
        let sv = Self::sv_rect(bounds);
        let hr = Self::hue_rect(bounds);
        let state = tree.state.downcast_mut::<PickerState>();

        match event {
            Event::Mouse(mouse::Event::ButtonPressed(Button::Left)) => {
                if let Some(pos) = cursor.position_over(sv) {
                    state.dragging = DragTarget::SvPlane;
                    self.publish_sv(pos, sv, shell);
                    return iced::event::Status::Captured;
                }
                if let Some(pos) = cursor.position_over(hr) {
                    state.dragging = DragTarget::HueBar;
                    self.publish_hue(pos, hr, shell);
                    return iced::event::Status::Captured;
                }
            }
            Event::Mouse(mouse::Event::CursorMoved { position }) => match state.dragging {
                DragTarget::SvPlane => {
                    self.publish_sv(position, sv, shell);
                    return iced::event::Status::Captured;
                }
                DragTarget::HueBar => {
                    self.publish_hue(position, hr, shell);
                    return iced::event::Status::Captured;
                }
                DragTarget::None => {}
            },
            Event::Mouse(mouse::Event::ButtonReleased(Button::Left)) => {
                if state.dragging != DragTarget::None {
                    state.dragging = DragTarget::None;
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
        let bounds = layout.bounds();
        let state = tree.state.downcast_ref::<PickerState>();
        if state.dragging != DragTarget::None {
            return mouse::Interaction::Crosshair;
        }
        if cursor.is_over(Self::sv_rect(bounds)) || cursor.is_over(Self::hue_rect(bounds)) {
            return mouse::Interaction::Crosshair;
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
        _cursor: Cursor,
        _viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        let sv = Self::sv_rect(bounds);
        let hr = Self::hue_rect(bounds);

        // 2D Saturation × Value grid
        let cw = sv.width / SV_COLS as f32;
        let ch = sv.height / SV_ROWS as f32;
        for row in 0..SV_ROWS {
            let v = 1.0 - ((row as f32 + 0.5) / SV_ROWS as f32);
            for col in 0..SV_COLS {
                let s = (col as f32 + 0.5) / SV_COLS as f32;
                let rgb = hsv_to_rgb(self.hue, s, v);
                renderer.fill_quad(
                    Quad {
                        bounds: Rectangle::new(
                            Point::new(sv.x + col as f32 * cw, sv.y + row as f32 * ch),
                            Size::new(cw + 0.6, ch + 0.6),
                        ),
                        ..Default::default()
                    },
                    Background::Color(Color::from_rgb8(rgb[0], rgb[1], rgb[2])),
                );
            }
        }

        // SV outer border
        renderer.fill_quad(
            Quad {
                bounds: sv,
                border: Border {
                    color: Color::from_rgba(1.0, 1.0, 1.0, 0.20),
                    width: 1.0,
                    radius: 4.0.into(),
                },
                shadow: Default::default(),
            },
            Background::Color(Color::TRANSPARENT),
        );

        // SV reticle
        let rx = sv.x + self.sat.clamp(0.0, 1.0) * sv.width;
        let ry = sv.y + (1.0 - self.val.clamp(0.0, 1.0)) * sv.height;
        let cur_rgb = hsv_to_rgb(self.hue, self.sat, self.val);
        renderer.fill_quad(
            Quad {
                bounds: Rectangle::new(Point::new(rx - 7.0, ry - 7.0), Size::new(14.0, 14.0)),
                border: Border {
                    color: Color::WHITE,
                    width: 2.0,
                    radius: 7.0.into(),
                },
                shadow: Default::default(),
            },
            Background::Color(Color::from_rgb8(cur_rgb[0], cur_rgb[1], cur_rgb[2])),
        );

        // Rainbow Hue bar
        let hw = hr.width / HUE_STEPS as f32;
        for i in 0..HUE_STEPS {
            let h = (i as f32 / HUE_STEPS as f32) * 360.0;
            let rgb = hsv_to_rgb(h, 1.0, 1.0);
            renderer.fill_quad(
                Quad {
                    bounds: Rectangle::new(
                        Point::new(hr.x + i as f32 * hw, hr.y),
                        Size::new(hw + 0.6, hr.height),
                    ),
                    ..Default::default()
                },
                Background::Color(Color::from_rgb8(rgb[0], rgb[1], rgb[2])),
            );
        }

        renderer.fill_quad(
            Quad {
                bounds: hr,
                border: Border {
                    color: Color::from_rgba(1.0, 1.0, 1.0, 0.20),
                    width: 1.0,
                    radius: 4.0.into(),
                },
                shadow: Default::default(),
            },
            Background::Color(Color::TRANSPARENT),
        );

        // Hue indicator bar
        let hx = hr.x + (self.hue.rem_euclid(360.0) / 360.0) * hr.width;
        renderer.fill_quad(
            Quad {
                bounds: Rectangle::new(
                    Point::new(hx - 3.0, hr.y - 2.0),
                    Size::new(6.0, hr.height + 4.0),
                ),
                border: Border {
                    color: Color::from_rgb8(15, 18, 24),
                    width: 1.5,
                    radius: 2.0.into(),
                },
                shadow: Default::default(),
            },
            Background::Color(Color::WHITE),
        );
    }
}

impl<'a> From<ColorPicker> for Element<'a, Message> {
    fn from(picker: ColorPicker) -> Self {
        Element::new(picker)
    }
}
