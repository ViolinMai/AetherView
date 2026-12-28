use aether_core::{UiFontStyle, UiThemePreset};
use iced::font::{Family, Stretch, Style as FontStyle, Weight};
use iced::widget::{button, container};
use iced::{Background, Border, Color, Font, Shadow, Theme, Vector};

pub const HEADER_HEIGHT: f32 = 42.0;
pub const TOP_SCRIM_HEIGHT: f32 = 76.0;
pub const LEFT_SIDEBAR_WIDTH: f32 = 240.0;
pub const RIGHT_PANEL_WIDTH: f32 = 296.0;

pub const FONT_REGULAR: Font = Font {
    family: Family::Name("SF Pro Display"),
    weight: Weight::Normal,
    stretch: Stretch::Normal,
    style: FontStyle::Normal,
};

pub const FONT_MEDIUM: Font = Font {
    family: Family::Name("SF Pro Display"),
    weight: Weight::Medium,
    stretch: Stretch::Normal,
    style: FontStyle::Normal,
};

pub const FONT_SEMIBOLD_ITALIC: Font = Font {
    family: Family::Name("SF Pro Display"),
    weight: Weight::Semibold,
    stretch: Stretch::Normal,
    style: FontStyle::Normal,
};

pub const FONT_BOLD: Font = Font {
    family: Family::Name("SF Pro Display"),
    weight: Weight::Bold,
    stretch: Stretch::Normal,
    style: FontStyle::Normal,
};

#[derive(Debug, Clone, Copy)]
pub struct FontSet {
    pub regular: Font,
    pub medium: Font,
    pub semibold: Font,
    pub bold: Font,
}

pub fn font_set_for(style: UiFontStyle) -> FontSet {
    match style {
        UiFontStyle::SfPro => FontSet {
            regular: FONT_REGULAR,
            medium: FONT_MEDIUM,
            semibold: FONT_BOLD,
            bold: FONT_BOLD,
        },
        UiFontStyle::SfItalic => FontSet {
            regular: FONT_SEMIBOLD_ITALIC,
            medium: FONT_SEMIBOLD_ITALIC,
            semibold: FONT_SEMIBOLD_ITALIC,
            bold: FONT_SEMIBOLD_ITALIC,
        },
        UiFontStyle::Hybrid => FontSet {
            regular: FONT_REGULAR,
            medium: FONT_MEDIUM,
            semibold: FONT_SEMIBOLD_ITALIC,
            bold: FONT_SEMIBOLD_ITALIC,
        },
    }
}

pub const ACCENT_SWATCHES: [(&str, [u8; 3]); 8] = [
    ("Blue", [10, 132, 255]),
    ("Emerald", [48, 209, 88]),
    ("Rose", [255, 55, 95]),
    ("Amber", [255, 159, 10]),
    ("Cyan", [100, 210, 255]),
    ("Indigo", [94, 92, 230]),
    ("Coral", [255, 105, 97]),
    ("Silver", [142, 142, 147]),
];

#[derive(Debug, Clone, Copy)]
pub struct UiPalette {
    pub bg_canvas: Color,
    pub bg_sidebar: Color,
    pub bg_grouped: Color,
    pub bg_card: Color,
    pub bg_card_hover: Color,
    pub bg_selected: Color,
    pub bg_pill: Color,
    pub border: Color,
    pub divider: Color,
    pub text_primary: Color,
    pub text_muted: Color,
    pub accent: Color,
    pub accent_hover: Color,
    pub accent_pressed: Color,
    pub accent_border: Color,
    pub accent_soft: Color,
    pub accent_text: Color,
    pub is_light: bool,
}

fn shift_rgb(rgb: [u8; 3], delta: f32) -> Color {
    let f = |c: u8| -> f32 {
        let v = c as f32 / 255.0;
        (v + delta).clamp(0.0, 1.0)
    };
    Color::from_rgb(f(rgb[0]), f(rgb[1]), f(rgb[2]))
}

impl UiPalette {
    pub fn from_config(preset: UiThemePreset, accent_rgb: [u8; 3]) -> Self {
        let accent = Color::from_rgb8(accent_rgb[0], accent_rgb[1], accent_rgb[2]);
        let accent_hover = shift_rgb(accent_rgb, 0.09);
        let accent_pressed = shift_rgb(accent_rgb, -0.09);
        let accent_border = shift_rgb(accent_rgb, 0.18);
        let accent_soft = Color { a: 0.24, ..accent };

        // Accessible text color on accent buttons based on perceived luminance.
        let luma = (0.2126 * accent_rgb[0] as f32
            + 0.7152 * accent_rgb[1] as f32
            + 0.0722 * accent_rgb[2] as f32)
            / 255.0;
        let accent_text = if luma > 0.66 {
            Color::from_rgb8(17, 19, 24)
        } else {
            Color::WHITE
        };

        match preset {
            UiThemePreset::Midnight | UiThemePreset::Obsidian => Self {
                bg_canvas: Color::BLACK,
                bg_sidebar: Color::from_rgb8(24, 24, 27),
                bg_grouped: Color::from_rgb8(36, 36, 40),
                bg_card: Color::from_rgb8(28, 28, 30),
                bg_card_hover: Color::from_rgb8(48, 48, 52),
                bg_selected: Color::from_rgb8(64, 64, 70),
                bg_pill: Color::from_rgba8(24, 24, 27, 0.92),
                border: Color::TRANSPARENT,
                divider: Color::from_rgb8(44, 44, 48),
                text_primary: Color::WHITE,
                text_muted: Color::from_rgb8(148, 148, 154),
                accent,
                accent_hover,
                accent_pressed,
                accent_border,
                accent_soft,
                accent_text,
                is_light: false,
            },
            UiThemePreset::Graphite => Self {
                bg_canvas: Color::from_rgb8(22, 22, 25),
                bg_sidebar: Color::from_rgb8(26, 26, 29),
                bg_grouped: Color::from_rgb8(36, 36, 41),
                bg_card: Color::from_rgb8(38, 38, 43),
                bg_card_hover: Color::from_rgb8(49, 49, 55),
                bg_selected: Color::from_rgb8(64, 64, 70),
                bg_pill: Color::from_rgba8(34, 34, 39, 0.93),
                border: Color::TRANSPARENT,
                divider: Color::from_rgba(1.0, 1.0, 1.0, 0.08),
                text_primary: Color::from_rgb8(238, 238, 242),
                text_muted: Color::from_rgb8(158, 158, 168),
                accent,
                accent_hover,
                accent_pressed,
                accent_border,
                accent_soft,
                accent_text,
                is_light: false,
            },
            UiThemePreset::Nord => Self {
                bg_canvas: Color::from_rgb8(34, 39, 49),
                bg_sidebar: Color::from_rgb8(40, 46, 58),
                bg_grouped: Color::from_rgb8(52, 59, 74),
                bg_card: Color::from_rgb8(56, 63, 79),
                bg_card_hover: Color::from_rgb8(67, 76, 94),
                bg_selected: Color::from_rgb8(76, 86, 106),
                bg_pill: Color::from_rgba8(46, 52, 64, 0.94),
                border: Color::TRANSPARENT,
                divider: Color::from_rgba(0.85, 0.87, 0.91, 0.09),
                text_primary: Color::from_rgb8(236, 239, 244),
                text_muted: Color::from_rgb8(164, 176, 196),
                accent,
                accent_hover,
                accent_pressed,
                accent_border,
                accent_soft,
                accent_text,
                is_light: false,
            },
            UiThemePreset::Light => Self {
                bg_canvas: Color::from_rgb8(244, 245, 248),
                bg_sidebar: Color::from_rgb8(249, 250, 252),
                bg_grouped: Color::WHITE,
                bg_card: Color::WHITE,
                bg_card_hover: Color::from_rgb8(238, 241, 247),
                bg_selected: Color::from_rgb8(229, 229, 234),
                bg_pill: Color::from_rgba8(255, 255, 255, 0.95),
                border: Color::from_rgba(0.06, 0.09, 0.16, 0.075),
                divider: Color::from_rgba(0.06, 0.09, 0.16, 0.09),
                text_primary: Color::from_rgb8(22, 26, 36),
                text_muted: Color::from_rgb8(100, 110, 128),
                accent,
                accent_hover,
                accent_pressed,
                accent_border,
                accent_soft,
                accent_text,
                is_light: true,
            },
        }
    }
}

pub fn resolve_iced_theme(p: UiPalette) -> Theme {
    Theme::custom(
        "AetherView".to_string(),
        iced::theme::Palette {
            background: p.bg_canvas,
            text: p.text_primary,
            primary: p.accent,
            success: Color::from_rgb8(34, 197, 94),
            danger: Color::from_rgb8(239, 68, 68),
        },
    )
}

pub fn rgb_to_hsv(r: u8, g: u8, b: u8) -> (f32, f32, f32) {
    let rf = r as f32 / 255.0;
    let gf = g as f32 / 255.0;
    let bf = b as f32 / 255.0;
    let max = rf.max(gf).max(bf);
    let min = rf.min(gf).min(bf);
    let delta = max - min;

    let h = if delta < 1e-5 {
        0.0
    } else if (max - rf).abs() < 1e-5 {
        60.0 * (((gf - bf) / delta).rem_euclid(6.0))
    } else if (max - gf).abs() < 1e-5 {
        60.0 * (((bf - rf) / delta) + 2.0)
    } else {
        60.0 * (((rf - gf) / delta) + 4.0)
    };
    let s = if max < 1e-5 { 0.0 } else { delta / max };
    (h.clamp(0.0, 360.0), s.clamp(0.0, 1.0), max.clamp(0.0, 1.0))
}

pub fn hsv_to_rgb(h: f32, s: f32, v: f32) -> [u8; 3] {
    let h = h.rem_euclid(360.0);
    let s = s.clamp(0.0, 1.0);
    let v = v.clamp(0.0, 1.0);

    let c = v * s;
    let x = c * (1.0 - ((h / 60.0).rem_euclid(2.0) - 1.0).abs());
    let m = v - c;

    let (r1, g1, b1) = if h < 60.0 {
        (c, x, 0.0)
    } else if h < 120.0 {
        (x, c, 0.0)
    } else if h < 180.0 {
        (0.0, c, x)
    } else if h < 240.0 {
        (0.0, x, c)
    } else if h < 300.0 {
        (x, 0.0, c)
    } else {
        (c, 0.0, x)
    };

    [
        ((r1 + m) * 255.0).round().clamp(0.0, 255.0) as u8,
        ((g1 + m) * 255.0).round().clamp(0.0, 255.0) as u8,
        ((b1 + m) * 255.0).round().clamp(0.0, 255.0) as u8,
    ]
}

pub fn top_bar_style(p: UiPalette) -> impl Fn(&Theme) -> container::Style {
    move |_theme: &Theme| {
        let grad = if p.is_light {
            iced::gradient::Linear::new(iced::Radians::PI)
                .add_stop(0.0, Color::from_rgba(0.0, 0.0, 0.0, 0.62))
                .add_stop(0.55, Color::from_rgba(0.0, 0.0, 0.0, 0.28))
                .add_stop(1.0, Color::from_rgba(0.0, 0.0, 0.0, 0.0))
        } else {
            iced::gradient::Linear::new(iced::Radians::PI)
                .add_stop(0.0, Color::from_rgba(0.0, 0.0, 0.0, 0.82))
                .add_stop(0.55, Color::from_rgba(0.0, 0.0, 0.0, 0.42))
                .add_stop(1.0, Color::from_rgba(0.0, 0.0, 0.0, 0.0))
        };
        container::Style {
            background: Some(Background::Gradient(iced::Gradient::Linear(grad))),
            border: Border::default(),
            shadow: Shadow::default(),
            ..Default::default()
        }
    }
}

pub fn scrim_icon_button_style(
    active: bool,
    gold_tint: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme: &Theme, status: button::Status| {
        let bg = if active {
            match status {
                button::Status::Hovered => Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.22))),
                button::Status::Pressed => Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.28))),
                _ => Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.16))),
            }
        } else {
            match status {
                button::Status::Hovered => Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.14))),
                button::Status::Pressed => Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.24))),
                _ => None,
            }
        };
        button::Style {
            background: bg,
            text_color: if active && gold_tint {
                Color::from_rgb8(255, 214, 10)
            } else {
                Color::WHITE
            },
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: 8.0.into(),
            },
            ..Default::default()
        }
    }
}

pub fn scrim_pill_button_style() -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme: &Theme, status: button::Status| {
        let bg = match status {
            button::Status::Hovered => Color::from_rgba(1.0, 1.0, 1.0, 0.18),
            button::Status::Pressed => Color::from_rgba(1.0, 1.0, 1.0, 0.25),
            _ => Color::from_rgba(1.0, 1.0, 1.0, 0.10),
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: Color::WHITE,
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: 8.0.into(),
            },
            ..Default::default()
        }
    }
}

pub fn sidebar_style(p: UiPalette) -> impl Fn(&Theme) -> container::Style {
    move |_theme: &Theme| container::Style {
        background: Some(Background::Color(p.bg_sidebar)),
        border: Border::default(),
        ..Default::default()
    }
}

pub fn hairline_style(p: UiPalette) -> impl Fn(&Theme) -> container::Style {
    move |_theme: &Theme| container::Style {
        background: Some(Background::Color(p.divider)),
        border: Border::default(),
        ..Default::default()
    }
}

pub fn grouped_card_style(p: UiPalette) -> impl Fn(&Theme) -> container::Style {
    move |_theme: &Theme| container::Style {
        background: Some(Background::Color(p.bg_grouped)),
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: 12.0.into(),
        },
        ..Default::default()
    }
}

pub fn menu_row_style(
    p: UiPalette,
    active: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme: &Theme, status: button::Status| {
        let bg = if active {
            Some(Background::Color(p.bg_selected))
        } else if matches!(status, button::Status::Hovered) {
            Some(Background::Color(p.bg_card_hover))
        } else if matches!(status, button::Status::Pressed) {
            Some(Background::Color(p.bg_selected))
        } else {
            None
        };
        button::Style {
            background: bg,
            text_color: p.text_primary,
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: 10.0.into(),
            },
            ..Default::default()
        }
    }
}

/// Completely transparent button style for items wrapped inside a `HoverCard`.
pub fn transparent_button_style(p: UiPalette) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme: &Theme, _status: button::Status| button::Style {
        background: None,
        text_color: p.text_primary,
        border: Border::default(),
        ..Default::default()
    }
}

/// Subtle heavier indicator tint for the `⋯` actions button inside a unified `HoverCard`.
pub fn card_more_button_style(p: UiPalette) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme: &Theme, status: button::Status| {
        let bg = match status {
            button::Status::Hovered => Some(Background::Color(if p.is_light {
                Color::from_rgba(0.0, 0.0, 0.0, 0.12)
            } else {
                Color::from_rgba(1.0, 1.0, 1.0, 0.14)
            })),
            button::Status::Pressed => Some(Background::Color(if p.is_light {
                Color::from_rgba(0.0, 0.0, 0.0, 0.18)
            } else {
                Color::from_rgba(1.0, 1.0, 1.0, 0.22)
            })),
            _ => None,
        };
        button::Style {
            background: bg,
            text_color: match status {
                button::Status::Hovered | button::Status::Pressed => p.text_primary,
                _ => p.text_muted,
            },
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: 8.0.into(),
            },
            ..Default::default()
        }
    }
}

/// Completely borderless floating item button: transparent at rest, ultra-subtle tint on hover.
pub fn floating_item_style(p: UiPalette) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme: &Theme, status: button::Status| {
        let bg = match status {
            button::Status::Hovered => Some(Background::Color(if p.is_light {
                Color::from_rgba(0.0, 0.0, 0.0, 0.05)
            } else {
                Color::from_rgba(1.0, 1.0, 1.0, 0.06)
            })),
            button::Status::Pressed => Some(Background::Color(if p.is_light {
                Color::from_rgba(0.0, 0.0, 0.0, 0.09)
            } else {
                Color::from_rgba(1.0, 1.0, 1.0, 0.10)
            })),
            _ => None,
        };
        button::Style {
            background: bg,
            text_color: p.text_primary,
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: 12.0.into(),
            },
            ..Default::default()
        }
    }
}

pub fn canvas_backdrop_style(p: UiPalette) -> impl Fn(&Theme) -> container::Style {
    move |_theme: &Theme| container::Style {
        background: Some(Background::Color(p.bg_canvas)),
        ..Default::default()
    }
}

pub fn floating_hud_pill_style(p: UiPalette) -> impl Fn(&Theme) -> container::Style {
    move |_theme: &Theme| container::Style {
        background: Some(Background::Color(p.bg_pill)),
        border: Border {
            color: p.border,
            width: 1.0,
            radius: 12.0.into(),
        },
        shadow: Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, if p.is_light { 0.14 } else { 0.44 }),
            offset: Vector::new(0.0, 4.0),
            blur_radius: 14.0,
        },
        ..Default::default()
    }
}

pub fn card_style(p: UiPalette) -> impl Fn(&Theme) -> container::Style {
    move |_theme: &Theme| container::Style {
        background: Some(Background::Color(p.bg_card)),
        border: Border {
            color: p.border,
            width: 1.0,
            radius: 12.0.into(),
        },
        ..Default::default()
    }
}

pub fn active_card_style(p: UiPalette) -> impl Fn(&Theme) -> container::Style {
    move |_theme: &Theme| container::Style {
        background: Some(Background::Color(p.bg_selected)),
        border: Border {
            color: p.accent,
            width: 1.0,
            radius: 12.0.into(),
        },
        ..Default::default()
    }
}

pub fn card_toggle_style(p: UiPalette, active: bool) -> impl Fn(&Theme) -> container::Style {
    move |_theme: &Theme| {
        if active {
            container::Style {
                background: Some(Background::Color(p.bg_selected)),
                border: Border {
                    color: p.accent,
                    width: 1.0,
                    radius: 12.0.into(),
                },
                ..Default::default()
            }
        } else {
            container::Style {
                background: Some(Background::Color(p.bg_card)),
                border: Border {
                    color: Color::TRANSPARENT,
                    width: 0.0,
                    radius: 12.0.into(),
                },
                ..Default::default()
            }
        }
    }
}

pub fn drop_zone_overlay_style(p: UiPalette) -> impl Fn(&Theme) -> container::Style {
    move |_theme: &Theme| container::Style {
        background: Some(Background::Color(if p.is_light {
            Color::from_rgba8(255, 255, 255, 0.94)
        } else {
            Color::from_rgba8(24, 24, 27, 0.94)
        })),
        border: Border {
            color: Color::from_rgba(1.0, 1.0, 1.0, if p.is_light { 0.14 } else { 0.16 }),
            width: 1.5,
            radius: 22.0.into(),
        },
        shadow: Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, 0.65),
            offset: Vector::new(0.0, 16.0),
            blur_radius: 40.0,
        },
        ..Default::default()
    }
}

pub fn icon_button_style(p: UiPalette) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme: &Theme, status: button::Status| {
        let hover_overlay = if p.is_light {
            Color::from_rgba(0.0, 0.0, 0.0, 0.08)
        } else {
            Color::from_rgba(1.0, 1.0, 1.0, 0.11)
        };
        let press_overlay = if p.is_light {
            Color::from_rgba(0.0, 0.0, 0.0, 0.14)
        } else {
            Color::from_rgba(1.0, 1.0, 1.0, 0.18)
        };
        let bg = match status {
            button::Status::Hovered => Some(Background::Color(hover_overlay)),
            button::Status::Pressed => Some(Background::Color(press_overlay)),
            _ => None,
        };
        button::Style {
            background: bg,
            text_color: p.text_primary,
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: 7.0.into(),
            },
            ..Default::default()
        }
    }
}

pub fn pill_button_style(p: UiPalette) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme: &Theme, status: button::Status| {
        let bg = match status {
            button::Status::Hovered => p.bg_card_hover,
            button::Status::Pressed => p.bg_selected,
            button::Status::Disabled => Color { a: 0.5, ..p.bg_card },
            _ => p.bg_card,
        };
        let text_color = match status {
            button::Status::Disabled => p.text_muted,
            _ => p.text_primary,
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color,
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: 9.0.into(),
            },
            ..Default::default()
        }
    }
}

pub fn accent_button_style(p: UiPalette) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme: &Theme, status: button::Status| {
        let bg = match status {
            button::Status::Hovered => p.accent_hover,
            button::Status::Pressed => p.accent_pressed,
            button::Status::Disabled => Color { a: 0.45, ..p.accent },
            _ => p.accent,
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: p.accent_text,
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: 8.0.into(),
            },
            ..Default::default()
        }
    }
}

pub fn pill_toggle_style(
    p: UiPalette,
    active: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme: &Theme, status: button::Status| {
        if active {
            let bg = match status {
                button::Status::Hovered => p.bg_selected,
                button::Status::Pressed => p.bg_selected,
                button::Status::Disabled => Color { a: 0.45, ..p.bg_selected },
                _ => p.bg_selected,
            };
            button::Style {
                background: Some(Background::Color(bg)),
                text_color: p.text_primary,
                border: Border {
                    color: Color::TRANSPARENT,
                    width: 0.0,
                    radius: 9.0.into(),
                },
                ..Default::default()
            }
        } else {
            let bg = match status {
                button::Status::Hovered => p.bg_card_hover,
                button::Status::Pressed => p.bg_selected,
                button::Status::Disabled => Color { a: 0.5, ..p.bg_card },
                _ => p.bg_card,
            };
            let text_color = match status {
                button::Status::Disabled => p.text_muted,
                _ => p.text_muted,
            };
            button::Style {
                background: Some(Background::Color(bg)),
                text_color,
                border: Border {
                    color: Color::TRANSPARENT,
                    width: 0.0,
                    radius: 9.0.into(),
                },
                ..Default::default()
            }
        }
    }
}

pub fn danger_button_style(_theme: &Theme, status: button::Status) -> button::Style {
    let bg = match status {
        button::Status::Hovered => Color::from_rgba(1.0, 0.27, 0.23, 0.28),
        button::Status::Pressed => Color::from_rgba(1.0, 0.27, 0.23, 0.36),
        _ => Color::from_rgba(1.0, 0.27, 0.23, 0.16),
    };
    button::Style {
        background: Some(Background::Color(bg)),
        text_color: Color::from_rgb8(255, 105, 97),
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: 9.0.into(),
        },
        ..Default::default()
    }
}

pub fn tab_button_style(
    p: UiPalette,
    active: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme: &Theme, status: button::Status| {
        let bg = if active {
            p.bg_selected
        } else if matches!(status, button::Status::Hovered) {
            p.bg_card_hover
        } else {
            p.bg_card
        };
        let fg = if active {
            p.text_primary
        } else {
            p.text_muted
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: fg,
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: 8.0.into(),
            },
            ..Default::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hsv_rgb_roundtrip_accurate() {
        let samples = [
            [139, 92, 246],
            [16, 185, 129],
            [244, 63, 94],
            [245, 158, 11],
            [255, 255, 255],
            [0, 0, 0],
        ];
        for rgb in samples {
            let (h, s, v) = rgb_to_hsv(rgb[0], rgb[1], rgb[2]);
            let back = hsv_to_rgb(h, s, v);
            for i in 0..3 {
                assert!(
                    (back[i] as i32 - rgb[i] as i32).abs() <= 1,
                    "roundtrip mismatch {:?} -> {:?}",
                    rgb,
                    back
                );
            }
        }
    }

    #[test]
    fn all_theme_presets_build_palettes() {
        for preset in UiThemePreset::ALL {
            let pal = UiPalette::from_config(preset, [139, 92, 246]);
            let _ = resolve_iced_theme(pal);
            assert_eq!(pal.is_light, preset == UiThemePreset::Light);
        }
    }
}
