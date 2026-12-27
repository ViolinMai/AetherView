use aether_core::UiThemePreset;
use iced::widget::{button, container};
use iced::{Background, Border, Color, Shadow, Theme, Vector};

pub const HEADER_HEIGHT: f32 = 42.0;
pub const LEFT_SIDEBAR_WIDTH: f32 = 240.0;
pub const RIGHT_PANEL_WIDTH: f32 = 296.0;

pub const ACCENT_SWATCHES: [(&str, [u8; 3]); 8] = [
    ("Violet", [139, 92, 246]),
    ("Emerald", [16, 185, 129]),
    ("Rose", [244, 63, 94]),
    ("Amber", [245, 158, 11]),
    ("Cyan", [6, 182, 212]),
    ("Crimson", [225, 29, 72]),
    ("Coral", [249, 115, 22]),
    ("Silver", [148, 163, 184]),
];

#[derive(Debug, Clone, Copy)]
pub struct UiPalette {
    pub bg_canvas: Color,
    pub bg_bar: Color,
    pub bg_sidebar: Color,
    pub bg_card: Color,
    pub bg_card_hover: Color,
    pub bg_pill: Color,
    pub bg_pill_hover: Color,
    pub border: Color,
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
            UiThemePreset::Midnight => Self {
                bg_canvas: Color::from_rgb8(13, 14, 17),
                bg_bar: Color::from_rgba8(18, 19, 25, 0.92),
                bg_sidebar: Color::from_rgb8(19, 20, 25),
                bg_card: Color::from_rgb8(26, 28, 35),
                bg_card_hover: Color::from_rgb8(36, 39, 49),
                bg_pill: Color::from_rgba8(20, 22, 29, 0.90),
                bg_pill_hover: Color::from_rgba8(44, 48, 60, 0.94),
                border: Color::from_rgba(1.0, 1.0, 1.0, 0.10),
                text_primary: Color::from_rgb8(232, 236, 245),
                text_muted: Color::from_rgb8(148, 160, 180),
                accent,
                accent_hover,
                accent_pressed,
                accent_border,
                accent_soft,
                accent_text,
                is_light: false,
            },
            UiThemePreset::Obsidian => Self {
                bg_canvas: Color::BLACK,
                bg_bar: Color::from_rgba8(10, 10, 12, 0.94),
                bg_sidebar: Color::from_rgb8(10, 10, 12),
                bg_card: Color::from_rgb8(18, 18, 22),
                bg_card_hover: Color::from_rgb8(28, 28, 34),
                bg_pill: Color::from_rgba8(14, 14, 18, 0.92),
                bg_pill_hover: Color::from_rgba8(34, 34, 42, 0.96),
                border: Color::from_rgba(1.0, 1.0, 1.0, 0.12),
                text_primary: Color::from_rgb8(242, 244, 248),
                text_muted: Color::from_rgb8(146, 150, 162),
                accent,
                accent_hover,
                accent_pressed,
                accent_border,
                accent_soft,
                accent_text,
                is_light: false,
            },
            UiThemePreset::Graphite => Self {
                bg_canvas: Color::from_rgb8(26, 26, 28),
                bg_bar: Color::from_rgba8(32, 32, 35, 0.93),
                bg_sidebar: Color::from_rgb8(31, 31, 34),
                bg_card: Color::from_rgb8(40, 40, 44),
                bg_card_hover: Color::from_rgb8(50, 50, 55),
                bg_pill: Color::from_rgba8(36, 36, 40, 0.92),
                bg_pill_hover: Color::from_rgba8(58, 58, 64, 0.95),
                border: Color::from_rgba(1.0, 1.0, 1.0, 0.10),
                text_primary: Color::from_rgb8(236, 236, 238),
                text_muted: Color::from_rgb8(162, 162, 170),
                accent,
                accent_hover,
                accent_pressed,
                accent_border,
                accent_soft,
                accent_text,
                is_light: false,
            },
            UiThemePreset::Nord => Self {
                bg_canvas: Color::from_rgb8(36, 41, 51),
                bg_bar: Color::from_rgba8(46, 52, 64, 0.93),
                bg_sidebar: Color::from_rgb8(46, 52, 64),
                bg_card: Color::from_rgb8(59, 66, 82),
                bg_card_hover: Color::from_rgb8(67, 76, 94),
                bg_pill: Color::from_rgba8(46, 52, 64, 0.92),
                bg_pill_hover: Color::from_rgba8(76, 86, 106, 0.95),
                border: Color::from_rgba(0.85, 0.87, 0.91, 0.14),
                text_primary: Color::from_rgb8(236, 239, 244),
                text_muted: Color::from_rgb8(166, 178, 198),
                accent,
                accent_hover,
                accent_pressed,
                accent_border,
                accent_soft,
                accent_text,
                is_light: false,
            },
            UiThemePreset::Light => Self {
                bg_canvas: Color::from_rgb8(242, 244, 248),
                bg_bar: Color::from_rgba8(255, 255, 255, 0.94),
                bg_sidebar: Color::from_rgb8(250, 251, 253),
                bg_card: Color::from_rgb8(255, 255, 255),
                bg_card_hover: Color::from_rgb8(238, 241, 247),
                bg_pill: Color::from_rgba8(255, 255, 255, 0.94),
                bg_pill_hover: Color::from_rgba8(232, 236, 244, 0.96),
                border: Color::from_rgba(0.06, 0.09, 0.16, 0.12),
                text_primary: Color::from_rgb8(24, 28, 38),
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
    move |_theme: &Theme| container::Style {
        background: Some(Background::Color(p.bg_bar)),
        border: Border {
            color: p.border,
            width: 1.0,
            radius: 0.0.into(),
        },
        shadow: Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, if p.is_light { 0.12 } else { 0.42 }),
            offset: Vector::new(0.0, 2.0),
            blur_radius: 12.0,
        },
        ..Default::default()
    }
}

pub fn sidebar_style(p: UiPalette) -> impl Fn(&Theme) -> container::Style {
    move |_theme: &Theme| container::Style {
        background: Some(Background::Color(p.bg_sidebar)),
        border: Border {
            color: p.border,
            width: 1.0,
            radius: 0.0.into(),
        },
        ..Default::default()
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
            radius: 11.0.into(),
        },
        shadow: Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, if p.is_light { 0.18 } else { 0.50 }),
            offset: Vector::new(0.0, 4.0),
            blur_radius: 16.0,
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
            radius: 8.0.into(),
        },
        ..Default::default()
    }
}

pub fn active_card_style(p: UiPalette) -> impl Fn(&Theme) -> container::Style {
    move |_theme: &Theme| container::Style {
        background: Some(Background::Color(p.accent_soft)),
        border: Border {
            color: p.accent_border,
            width: 1.5,
            radius: 8.0.into(),
        },
        ..Default::default()
    }
}

pub fn card_toggle_style(p: UiPalette, active: bool) -> impl Fn(&Theme) -> container::Style {
    move |_theme: &Theme| {
        if active {
            container::Style {
                background: Some(Background::Color(p.accent_soft)),
                border: Border {
                    color: p.accent_border,
                    width: 1.5,
                    radius: 8.0.into(),
                },
                ..Default::default()
            }
        } else {
            container::Style {
                background: Some(Background::Color(p.bg_card)),
                border: Border {
                    color: p.border,
                    width: 1.0,
                    radius: 8.0.into(),
                },
                ..Default::default()
            }
        }
    }
}

pub fn drop_zone_overlay_style(p: UiPalette) -> impl Fn(&Theme) -> container::Style {
    move |_theme: &Theme| container::Style {
        background: Some(Background::Color(p.accent_soft)),
        border: Border {
            color: p.accent_border,
            width: 2.5,
            radius: 16.0.into(),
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
            button::Status::Pressed => p.bg_pill_hover,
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
                color: p.border,
                width: 1.0,
                radius: 6.0.into(),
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
                color: p.accent_border,
                width: 1.0,
                radius: 6.0.into(),
            },
            ..Default::default()
        }
    }
}

pub fn icon_toggle_style(
    p: UiPalette,
    active: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme: &Theme, status: button::Status| {
        if active {
            button::Style {
                background: Some(Background::Color(p.accent)),
                text_color: p.accent_text,
                border: Border {
                    color: p.accent_border,
                    width: 1.0,
                    radius: 7.0.into(),
                },
                ..Default::default()
            }
        } else {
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
}

pub fn pill_toggle_style(
    p: UiPalette,
    active: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme: &Theme, status: button::Status| {
        if active {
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
                    color: p.accent_border,
                    width: 1.0,
                    radius: 6.0.into(),
                },
                ..Default::default()
            }
        } else {
            let bg = match status {
                button::Status::Hovered => p.bg_card_hover,
                button::Status::Pressed => p.bg_pill_hover,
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
                    color: p.border,
                    width: 1.0,
                    radius: 6.0.into(),
                },
                ..Default::default()
            }
        }
    }
}

pub fn danger_button_style(_theme: &Theme, status: button::Status) -> button::Style {
    let bg = match status {
        button::Status::Hovered => Color::from_rgb8(185, 28, 28),
        button::Status::Pressed => Color::from_rgb8(153, 27, 27),
        _ => Color::from_rgb8(127, 29, 29),
    };
    button::Style {
        background: Some(Background::Color(bg)),
        text_color: Color::from_rgb8(254, 226, 226),
        border: Border {
            color: Color::from_rgb8(220, 38, 38),
            width: 1.0,
            radius: 6.0.into(),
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
            p.accent
        } else if matches!(status, button::Status::Hovered) {
            p.bg_card_hover
        } else {
            p.bg_card
        };
        let fg = if active {
            p.accent_text
        } else {
            p.text_muted
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: fg,
            border: Border {
                color: if active { p.accent_border } else { p.border },
                width: 1.0,
                radius: 6.0.into(),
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
