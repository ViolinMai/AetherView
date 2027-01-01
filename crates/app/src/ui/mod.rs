mod home;
mod library;
mod panels;
mod sidebar;

use crate::app::messages::{ActiveContentType, ContextMenuTarget, Message};
use crate::app::AetherApp;
use crate::icons::{icon, IconKind};
use crate::theme::{
    accent_button_style, card_style, drop_zone_overlay_style, floating_hud_pill_style,
    icon_button_style, pill_button_style, scrim_icon_button_style, scrim_pill_button_style,
    top_bar_style, UiPalette, ACCENT_SWATCHES, HEADER_HEIGHT, TOP_SCRIM_HEIGHT,
};
use crate::widgets::color_picker::ColorPicker;
use crate::widgets::doc_viewport::DocumentViewport;
use crate::widgets::image_viewport::InteractiveViewport;
use crate::widgets::slide_overlay::SlideOverlay;
use aether_core::{AppMode, HomeBgFitMode, ServerAutoStart, UiFontStyle, UiThemePreset, ZoomMode};
use iced::widget::text::{IntoFragment, Shaping, Wrapping};
use iced::widget::{
    button, column, container, horizontal_space, row, scrollable, slider, text, text_input,
    tooltip, vertical_space, Column, Row, Stack,
};
use iced::{Alignment, Background, Border, Color, Element, Length, Shadow, Vector};

/// Prepends Unicode LRM (`\u{200E}`) so Arabic/BiDi lines stay strictly left-aligned
/// while preserving proper Arabic cursive shaping via HarfBuzz.
pub fn force_ltr_str(s: &str) -> String {
    if s.is_ascii() || s.starts_with('\u{200E}') {
        s.to_string()
    } else {
        format!("\u{200E}{s}")
    }
}

/// Unicode / Arabic-safe LTR text helper using `Shaping::Advanced` (HarfBuzz + BiDi + font fallback).
pub fn u_text<'a>(content: impl IntoFragment<'a>) -> iced::widget::Text<'a> {
    let frag = content.into_fragment();
    if frag.is_ascii() || frag.starts_with('\u{200E}') {
        text(frag).shaping(Shaping::Advanced)
    } else {
        text(format!("\u{200E}{frag}")).shaping(Shaping::Advanced)
    }
}

pub fn u_text_font<'a>(
    content: impl IntoFragment<'a>,
    font: iced::Font,
) -> iced::widget::Text<'a> {
    let frag = content.into_fragment();
    if frag.is_ascii() || frag.starts_with('\u{200E}') {
        text(frag).font(font).shaping(Shaping::Advanced)
    } else {
        text(format!("\u{200E}{frag}"))
            .font(font)
            .shaping(Shaping::Advanced)
    }
}

/// Sleek solid opaque dark hover tooltip explaining any button or action (zero pixelated borders!).
pub fn tip<'a>(
    content: impl Into<Element<'a, Message>>,
    label: impl IntoFragment<'a>,
    position: tooltip::Position,
) -> Element<'a, Message> {
    tooltip(
        content,
        container(
            u_text(label)
                .size(12)
                .color(Color::from_rgb8(242, 242, 247)),
        )
        .padding([6, 11])
        .style(|_| container::Style {
            background: Some(Background::Color(Color::from_rgb8(28, 28, 32))),
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: 6.0.into(),
            },
            shadow: Shadow {
                color: Color::from_rgba(0.0, 0.0, 0.0, 0.60),
                offset: Vector::new(0.0, 4.0),
                blur_radius: 14.0,
            },
            ..Default::default()
        }),
        position,
    )
    .gap(6)
    .into()
}

impl AetherApp {
    pub fn txt<'a>(&self, content: impl IntoFragment<'a>) -> iced::widget::Text<'a> {
        u_text_font(content, self.font_set.regular)
    }

    pub fn txt_med<'a>(&self, content: impl IntoFragment<'a>) -> iced::widget::Text<'a> {
        u_text_font(content, self.font_set.medium)
    }

    pub fn txt_semi<'a>(&self, content: impl IntoFragment<'a>) -> iced::widget::Text<'a> {
        u_text_font(content, self.font_set.semibold)
    }

    pub fn txt_bold<'a>(&self, content: impl IntoFragment<'a>) -> iced::widget::Text<'a> {
        u_text_font(content, self.font_set.bold)
    }

    pub fn view(&self) -> Element<'_, Message> {
        let p = self.palette;

        if self.is_dragging_files {
            return self.view_wayland_drop_overlay(p);
        }

        let base_layout: Element<'_, Message> = if self.is_viewer_overlay_mode() {
            // Viewer mode (windowed OR fullscreen): media fills 100% of the window!
            // Top bar & bottom HUD float on top with silky slide-in / slide-out animation.
            let mut main_row = Row::new().width(Length::Fill).height(Length::Fill);

            if !self.is_fullscreen && self.config.show_sidebar {
                main_row = main_row.push(self.view_left_sidebar());
            }

            main_row = main_row.push(self.view_active_canvas());

            if !self.is_fullscreen {
                if let Some(right_panel) = self.view_right_contextual_panel() {
                    main_row = main_row.push(right_panel);
                }
            }

            let top_eased = 1.0 - (1.0 - self.top_bar_anim.clamp(0.0, 1.0)).powi(3);
            let top_visible = top_eased > 0.01;
            let top_interactive = top_eased > 0.18;

            let bot_eased = 1.0 - (1.0 - self.bottom_hud_anim.clamp(0.0, 1.0)).powi(3);
            let bot_visible = bot_eased > 0.01;
            let bot_interactive = bot_eased > 0.18;

            let top_offset = -(TOP_SCRIM_HEIGHT + 8.0) * (1.0 - top_eased);
            let bottom_offset = 64.0 * (1.0 - bot_eased);

            let top_bar_overlay = SlideOverlay::new(
                self.view_header_bar(p),
                top_offset,
                top_visible,
                top_interactive,
            );

            let bottom_hud_overlay = SlideOverlay::new(
                self.view_bottom_hud(p),
                bottom_offset,
                bot_visible,
                bot_interactive,
            );

            let mut stack = Stack::new().push(
                container(crate::widgets::transition_slide::TransitionSlide::new(
                    main_row,
                    self.view_slide_x,
                    self.view_slide_y,
                ))
                .width(Length::Fill)
                .height(Length::Fill),
            );

            if let Some(err) = &self.error_banner {
                stack = stack.push(
                    column![
                        vertical_space(),
                        container(
                            row![
                                u_text(format!("Error: {}", err))
                                    .size(12)
                                    .wrapping(Wrapping::None)
                                    .color(Color::from_rgb8(254, 202, 202)),
                                horizontal_space(),
                            ]
                            .padding([4, 12]),
                        )
                        .width(Length::Fill)
                        .style(|_| container::Style {
                            background: Some(Background::Color(Color::from_rgb8(127, 29, 29))),
                            ..Default::default()
                        }),
                    ]
                    .width(Length::Fill)
                    .height(Length::Fill),
                );
            }

            // Floating Live-Text selection copy pill at top-center when OCR words are selected!
            if self.mode == AppMode::OcrInspector && !self.selected_ocr_words.is_empty() {
                let sel_pill = container(
                    row![
                        u_text(format!("{} word(s)", self.selected_ocr_words.len()))
                            .size(11)
                            .color(p.text_primary),
                        button(
                            row![icon(IconKind::Copy, 13.0), u_text("Copy (Ctrl+C)").size(11)]
                                .spacing(5)
                                .align_y(Alignment::Center),
                        )
                        .padding([4, 9])
                        .style(accent_button_style(p))
                        .on_press(Message::CopyOcrSelection),
                        button(u_text("Copy All").size(11))
                            .padding([4, 8])
                            .style(pill_button_style(p))
                            .on_press(Message::CopyAllOcrText),
                        button(icon(IconKind::Close, 12.0))
                            .padding([4, 6])
                            .style(icon_button_style(p))
                            .on_press(Message::OcrClearSelection),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                )
                .padding([4, 8])
                .style(floating_hud_pill_style(p));

                stack = stack.push(
                    column![
                        row![horizontal_space(), sel_pill, horizontal_space()]
                            .padding([HEADER_HEIGHT + 12.0, 16.0]),
                        vertical_space(),
                    ]
                    .width(Length::Fill)
                    .height(Length::Fill),
                );
            }

            stack = stack
                .push(
                    column![top_bar_overlay, vertical_space()]
                        .width(Length::Fill)
                        .height(Length::Fill),
                )
                .push(
                    column![vertical_space(), bottom_hud_overlay]
                        .width(Length::Fill)
                        .height(Length::Fill),
                );

            stack.width(Length::Fill).height(Length::Fill).into()
        } else {
            // Home Hub & Manga Library View: seamless Panels-style split shell (no detached top bar!).
            let main_content = match self.content_type {
                ActiveContentType::Library => self.view_library_grid(),
                _ => self.view_home_main(),
            };
            self.view_home_split_shell(main_content)
        };

        // Invariant 3-slot Stack preserves slot 0's widget::Tree (all scrollable offsets & GridState!)
        // when Context Menu or Settings/Diagnostics modals open or close.
        let modal_layer: Element<'_, Message> = if self.show_settings_modal {
            self.view_settings_modal(p)
        } else if self.show_diagnostics_modal {
            self.view_compatibility_modal(p)
        } else {
            row![].into()
        };

        let ctx_layer: Element<'_, Message> = if let Some(menu) = &self.context_menu {
            self.view_context_menu_overlay(p, menu)
        } else {
            row![].into()
        };

        Stack::new()
            .push(base_layout)
            .push(modal_layer)
            .push(ctx_layer)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }

    fn view_header_bar(&self, p: UiPalette) -> Element<'_, Message> {
        let mut left_group = row![
            tip(
                button(icon(IconKind::OpenFile, 16.0))
                    .padding([6, 8])
                    .style(scrim_icon_button_style(false, false))
                    .on_press(Message::RequestOpenFiles),
                "Open File (Ctrl+O)",
                tooltip::Position::Bottom,
            ),
            tip(
                button(icon(IconKind::OpenFolder, 16.0))
                    .padding([6, 8])
                    .style(scrim_icon_button_style(false, false))
                    .on_press(Message::RequestOpenDirectory),
                "Open Folder / Manga Library",
                tooltip::Position::Bottom,
            ),
        ]
        .spacing(4)
        .align_y(Alignment::Center);

        if self.content_type != ActiveContentType::None {
            left_group = left_group.push(tip(
                button(icon(IconKind::Home, 16.0))
                    .padding([6, 8])
                    .style(scrim_icon_button_style(false, false))
                    .on_press(Message::GoHome),
                "Home — Tracked Series",
                tooltip::Position::Bottom,
            ));
        }

        if self.content_type == ActiveContentType::Library
            || (!self.library_items.is_empty() && self.is_active_file_in_tracked_library())
        {
            if self.content_type != ActiveContentType::Library {
                left_group = left_group.push(tip(
                    button(icon(IconKind::Library, 16.0))
                        .padding([6, 8])
                        .style(scrim_icon_button_style(false, false))
                        .on_press(Message::ReturnToLibrary),
                    "Back to Folder Library",
                    tooltip::Position::Bottom,
                ));
            }
        }

        if self.content_type == ActiveContentType::Library && self.last_reading_session.is_some() {
            left_group = left_group.push(tip(
                button(
                    row![
                        icon(IconKind::ArrowLeft, 14.0),
                        u_text("Back").size(11).color(Color::WHITE),
                    ]
                    .spacing(5)
                    .align_y(Alignment::Center),
                )
                .padding([5, 10])
                .style(scrim_pill_button_style())
                .on_press(Message::ResumeReading),
                "Return to where you left off (Esc)",
                tooltip::Position::Bottom,
            ));
        }

        if self.content_type == ActiveContentType::Library || self.is_active_file_in_tracked_library()
        {
            let is_tracked = self.is_current_folder_tracked();
            left_group = left_group.push(tip(
                button(icon(
                    if is_tracked {
                        IconKind::StarFilled
                    } else {
                        IconKind::StarOutline
                    },
                    16.0,
                ))
                .padding([6, 8])
                .style(scrim_icon_button_style(is_tracked, true))
                .on_press(Message::ToggleTrackCurrentFolder),
                if is_tracked {
                    "Tracking enabled ★ — Saves progress, Read badges & auto-resume (click to pause)"
                } else {
                    "Track this manga/folder ★ — Save progress, Read badges & resume where you left off"
                },
                tooltip::Position::Bottom,
            ));
        }

        let fs_icon = if self.is_fullscreen {
            IconKind::ExitFullscreen
        } else {
            IconKind::Fullscreen
        };
        left_group = left_group.push(tip(
            button(icon(fs_icon, 16.0))
                .padding([6, 8])
                .style(scrim_icon_button_style(self.is_fullscreen, false))
                .on_press(Message::ToggleFullscreen),
            if self.is_fullscreen {
                "Exit Fullscreen (Double-Click / Esc)"
            } else {
                "Borderless Fullscreen (Double-Click / F / F11)"
            },
            tooltip::Position::Bottom,
        ));

        let raw_title = match self.content_type {
            ActiveContentType::Library => self
                .library_root
                .as_ref()
                .and_then(|d| d.file_name())
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_else(|| "Library".into()),
            ActiveContentType::Pdf => self
                .pdf_doc
                .as_ref()
                .map(|d| d.title.clone())
                .unwrap_or_else(|| "PDF".into()),
            ActiveContentType::Cbz => self
                .cbz_doc
                .as_ref()
                .and_then(|d| d.archive_path.file_name())
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_else(|| "Comic.cbz".into()),
            ActiveContentType::Image => self
                .active_frame
                .as_ref()
                .map(|f| f.metadata.file_name.clone())
                .unwrap_or_else(|| "AetherView".into()),
            ActiveContentType::None => "AetherView".to_string(),
        };

        let title_str = match self.content_type {
            ActiveContentType::None => "AetherView".to_string(),
            ActiveContentType::Library => format!(
                "{}   ·   {} items",
                Self::truncate_title(&raw_title, 34),
                self.library_items.len()
            ),
            _ => format!(
                "{}   ·   {}",
                Self::truncate_title(&raw_title, 34),
                self.header_counter_text()
            ),
        };

        let mut right_group = Row::new().spacing(4).align_y(Alignment::Center);

        if self.is_viewer_overlay_mode() {
            match self.content_type {
                ActiveContentType::Pdf | ActiveContentType::Cbz => {
                    let layout_icon = match self.doc_layout_mode {
                        crate::app::messages::DocumentLayoutMode::ContinuousVertical => {
                            IconKind::VerticalScroll
                        }
                        crate::app::messages::DocumentLayoutMode::SinglePage => {
                            IconKind::SinglePage
                        }
                        crate::app::messages::DocumentLayoutMode::TwoPageSpread => {
                            IconKind::TwoPageSpread
                        }
                    };
                    right_group = right_group.push(tip(
                        button(
                            row![
                                icon(layout_icon, 15.0),
                                u_text(self.doc_layout_mode.label())
                                    .size(11)
                                    .color(Color::WHITE),
                            ]
                            .spacing(5)
                            .align_y(Alignment::Center),
                        )
                        .padding([5, 8])
                        .style(scrim_pill_button_style())
                        .on_press(Message::CycleDocLayoutMode),
                        "Cycle Layout: Scroll / Single / Spread (D)",
                        tooltip::Position::Bottom,
                    ));

                    let is_mummified = self
                        .current_doc_path()
                        .map(|cp| self.mummified_store.is_path_mummified(&cp))
                        .unwrap_or(false);
                    let mum_label = if self.mummify_in_progress {
                        "..."
                    } else if is_mummified {
                        "Mummified ✓"
                    } else {
                        "Mummify"
                    };
                    right_group = right_group.push(tip(
                        button(
                            u_text(mum_label)
                                .size(11)
                                .color(if is_mummified {
                                    Color::from_rgb8(48, 209, 88)
                                } else {
                                    Color::WHITE
                                }),
                        )
                        .padding([5, 9])
                        .style(scrim_pill_button_style())
                        .on_press_maybe(
                            (!self.mummify_in_progress).then_some(Message::MummifyCurrentChapter),
                        ),
                        "Mummify current chapter — save an independent copy outside the manga folder",
                        tooltip::Position::Bottom,
                    ));

                    if self.content_type == ActiveContentType::Pdf {
                        right_group = right_group
                            .push(tip(
                                button(icon(IconKind::Search, 16.0))
                                    .padding([6, 8])
                                    .style(scrim_icon_button_style(false, false))
                                    .on_press(Message::OpenSearch),
                                "Search Inside PDF (Ctrl+F)",
                                tooltip::Position::Bottom,
                            ))
                            .push(tip(
                                button(icon(IconKind::RotateCw, 16.0))
                                    .padding([6, 8])
                                    .style(scrim_icon_button_style(false, false))
                                    .on_press(Message::DocRotateCw),
                                "Rotate Pages 90° CW",
                                tooltip::Position::Bottom,
                            ));
                    }
                }
                ActiveContentType::Image => {
                    let is_edit = self.mode == AppMode::ImageEditor;
                    let next_edit = if is_edit {
                        AppMode::ImageViewer
                    } else {
                        AppMode::ImageEditor
                    };
                    right_group = right_group
                        .push(tip(
                            button(icon(IconKind::RotateCw, 16.0))
                                .padding([6, 8])
                                .style(scrim_icon_button_style(false, false))
                                .on_press(Message::DocRotateCw),
                            "Rotate 90° CW (Ctrl+R)",
                            tooltip::Position::Bottom,
                        ))
                        .push(tip(
                            button(icon(IconKind::Crop, 16.0))
                                .padding([6, 8])
                                .style(scrim_icon_button_style(is_edit, false))
                                .on_press(Message::SetMode(next_edit)),
                            "Image Editor & Crop (E)",
                            tooltip::Position::Bottom,
                        ));
                }
                _ => {}
            }

            let is_ocr = self.mode == AppMode::OcrInspector;
            let next_ocr_mode = match self.content_type {
                ActiveContentType::Pdf => AppMode::PdfViewer,
                ActiveContentType::Cbz => AppMode::ComicReader,
                _ => AppMode::ImageViewer,
            };

            right_group = right_group
                .push(tip(
                    button(icon(IconKind::OcrScan, 16.0))
                        .padding([6, 8])
                        .style(scrim_icon_button_style(is_ocr, false))
                        .on_press(if is_ocr {
                            Message::SetMode(next_ocr_mode)
                        } else {
                            Message::RunOcrCurrent
                        }),
                    "Live Text OCR Scan — AR/EN (Ctrl+Shift+O)",
                    tooltip::Position::Bottom,
                ))
                .push(tip(
                    button(icon(IconKind::InfoCircle, 16.0))
                        .padding([6, 8])
                        .style(scrim_icon_button_style(
                            self.config.show_info_panel
                                && !matches!(self.mode, AppMode::ImageEditor | AppMode::OcrInspector),
                            false,
                        ))
                        .on_press(Message::ToggleInfoPanel),
                    "Properties & GPU Telemetry (I)",
                    tooltip::Position::Bottom,
                ))
                .push(tip(
                    button(icon(IconKind::SidebarMenu, 16.0))
                        .padding([6, 8])
                        .style(scrim_icon_button_style(self.config.show_sidebar, false))
                        .on_press(Message::ToggleSidebar),
                    "Toggle Sidebar (Tab / B)",
                    tooltip::Position::Bottom,
                ));
        }

        // Settings gear icon always accessible from top bar (also via Ctrl+Alt+S).
        right_group = right_group.push(tip(
            button(icon(IconKind::Settings, 16.0))
                .padding([6, 8])
                .style(scrim_icon_button_style(self.show_settings_modal, false))
                .on_press(Message::ToggleSettingsModal),
            "Theme & Color Settings (Ctrl+Alt+S)",
            tooltip::Position::Bottom,
        ));

        let controls_row = row![left_group, horizontal_space(), right_group]
            .align_y(Alignment::Center)
            .width(Length::Fill)
            .height(Length::Fixed(HEADER_HEIGHT))
            .padding([0, 10]);

        let title_overlay = container(
            u_text(title_str)
                .size(12)
                .wrapping(Wrapping::None)
                .color(Color::WHITE),
        )
        .width(Length::Fill)
        .height(Length::Fixed(HEADER_HEIGHT))
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .padding([0, 230]);

        let header_stack = Stack::new().push(title_overlay).push(controls_row);

        // True cinema-grade top dimming gradient scrim (fades smoothly to 0% alpha — zero solid bar!)
        container(column![header_stack, vertical_space()].width(Length::Fill))
            .width(Length::Fill)
            .height(Length::Fixed(TOP_SCRIM_HEIGHT))
            .style(top_bar_style(p))
            .into()
    }

    fn view_bottom_hud(&self, p: UiPalette) -> Element<'_, Message> {
        let total_items = match self.content_type {
            ActiveContentType::Pdf | ActiveContentType::Cbz => self.current_doc_page_count(),
            ActiveContentType::Image => self.directory_files.len(),
            _ => 0,
        };

        let is_endless = self.is_desktop_endless_active();
        let center_counter: Element<'_, Message> = if is_endless {
            let ch_lbl = self
                .current_chapter_entry()
                .map(|e| crate::app::document::short_chapter_number_label(&e.title))
                .unwrap_or_else(|| "Endless".into());
            container(
                u_text(ch_lbl)
                    .size(12)
                    .color(p.text_primary)
                    .wrapping(Wrapping::None),
            )
            .padding([4, 12])
            .into()
        } else if self.page_jump_editing {
            row![
                text_input("Page / % / +N", &self.page_jump_input)
                    .id(self.page_jump_input_id.clone())
                    .width(Length::Fixed(64.0))
                    .size(11)
                    .padding([3, 6])
                    .on_input(Message::PageJumpInputChanged)
                    .on_submit(Message::PageJumpSubmit),
                u_text(format!("/ {}", total_items))
                    .size(11)
                    .color(p.text_muted)
                    .wrapping(Wrapping::None),
                button(icon(IconKind::Close, 11.0))
                    .padding([3, 4])
                    .style(icon_button_style(p))
                    .on_press(Message::CancelPageJumpEdit),
            ]
            .spacing(4)
            .align_y(Alignment::Center)
            .into()
        } else {
            tip(
                button(
                    u_text(self.header_counter_text())
                        .size(11)
                        .color(p.text_primary)
                        .wrapping(Wrapping::None),
                )
                .padding([4, 8])
                .style(icon_button_style(p))
                .on_press(Message::StartPageJumpEdit),
                "Click to jump to page (e.g. 42, 50%, +10, last)",
                tooltip::Position::Top,
            )
        };

        let nav_pill = container(
            row![
                tip(
                    button(icon(IconKind::ChevronLeft, 15.0))
                        .padding([6, 9])
                        .style(icon_button_style(p))
                        .on_press(if is_endless {
                            Message::PrevChapter
                        } else {
                            Message::PrevItem
                        }),
                    if is_endless {
                        "Previous Chapter"
                    } else {
                        "Previous (←)"
                    },
                    tooltip::Position::Top,
                ),
                center_counter,
                tip(
                    button(icon(IconKind::ChevronRight, 15.0))
                        .padding([6, 9])
                        .style(icon_button_style(p))
                        .on_press(if is_endless {
                            Message::NextChapter
                        } else {
                            Message::NextItem
                        }),
                    if is_endless {
                        "Next Chapter"
                    } else {
                        "Next (→)"
                    },
                    tooltip::Position::Top,
                ),
            ]
            .spacing(4)
            .align_y(Alignment::Center),
        )
        .padding([2, 6])
        .style(floating_hud_pill_style(p));

        let zoom_text = if matches!(
            self.content_type,
            ActiveContentType::Pdf | ActiveContentType::Cbz
        ) {
            format!("{:.0}%", self.doc_zoom * 100.0)
        } else {
            match self.zoom_mode {
                ZoomMode::FitWindow => "Fit".to_string(),
                ZoomMode::ActualSize => "100%".to_string(),
                _ => format!("{:.0}%", self.zoom_scale * 100.0),
            }
        };

        let mut zoom_row = row![
            tip(
                button(icon(IconKind::Minus, 14.0))
                    .padding([5, 7])
                    .style(icon_button_style(p))
                    .on_press(Message::ZoomOut),
                "Zoom Out (-)",
                tooltip::Position::Top,
            ),
            tip(
                button(u_text(zoom_text).size(12).wrapping(Wrapping::None))
                    .padding([5, 10])
                    .style(icon_button_style(p))
                    .on_press(Message::ToggleFitOrActual),
                "Toggle Fit Window / 100% Actual Size",
                tooltip::Position::Top,
            ),
            tip(
                button(icon(IconKind::Plus, 14.0))
                    .padding([5, 7])
                    .style(icon_button_style(p))
                    .on_press(Message::ZoomIn),
                "Zoom In (+)",
                tooltip::Position::Top,
            ),
        ]
        .spacing(2)
        .align_y(Alignment::Center);

        if matches!(
            self.content_type,
            ActiveContentType::Pdf | ActiveContentType::Cbz
        ) {
            zoom_row = zoom_row.push(tip(
                button(icon(IconKind::FitWidth, 14.0))
                    .padding([5, 7])
                    .style(scrim_icon_button_style(self.doc_page_gap == 0.0, false))
                    .on_press(Message::ToggleDocGap),
                "Toggle Seamless Webtoon / Page Gap",
                tooltip::Position::Top,
            ));
        }

        let zoom_pill = container(zoom_row)
            .padding([2, 4])
            .style(floating_hud_pill_style(p));

        row![nav_pill, horizontal_space(), zoom_pill]
            .align_y(Alignment::Center)
            .padding([12, 18])
            .width(Length::Fill)
            .into()
    }

    fn header_counter_text(&self) -> String {
        match self.content_type {
            ActiveContentType::Pdf | ActiveContentType::Cbz => {
                format!(
                    "{} / {}",
                    self.current_doc_page_index() + 1,
                    self.current_doc_page_count()
                )
            }
            ActiveContentType::Image => {
                if self.directory_files.is_empty() {
                    "1 / 1".into()
                } else {
                    format!("{} / {}", self.current_index + 1, self.directory_files.len())
                }
            }
            _ => String::new(),
        }
    }

    fn truncate_title(s: &str, max_chars: usize) -> String {
        let count = s.chars().count();
        if count <= max_chars {
            return s.to_string();
        }
        let head: String = s.chars().take(max_chars / 2 - 1).collect();
        let tail: String = s.chars().skip(count - (max_chars / 2 - 2)).collect();
        format!("{}…{}", head, tail)
    }

    fn view_active_canvas(&self) -> Element<'_, Message> {
        let p = self.palette;
        match self.content_type {
            ActiveContentType::Library => self.view_library_grid(),
            ActiveContentType::Pdf | ActiveContentType::Cbz => {
                let default_aspect = match self.content_type {
                    ActiveContentType::Pdf => self
                        .pdf_doc
                        .as_ref()
                        .map(|d| d.default_aspect)
                        .unwrap_or(1.0 / 1.4142),
                    ActiveContentType::Cbz => {
                        self.cbz_doc.as_ref().map(|d| d.default_aspect).unwrap_or(0.7)
                    }
                    _ => 0.7,
                };
                let endless_div_lbl = self
                    .endless_next
                    .as_ref()
                    .map(|n| crate::app::document::short_chapter_number_label(&n.title));
                Element::from(DocumentViewport {
                    page_count: self.current_doc_page_count(),
                    current_page: self.current_doc_page_index(),
                    layout_mode: self.doc_layout_mode,
                    reading_direction: self.cbz_direction,
                    scroll_y: self.doc_scroll_y,
                    doc_zoom: self.doc_zoom,
                    doc_pan_x: self.doc_pan_x,
                    rotation_deg: self.doc_rotation_deg,
                    default_aspect,
                    page_gap: self.doc_page_gap,
                    is_cbz: self.content_type == ActiveContentType::Cbz,
                    is_fullscreen: self.is_fullscreen,
                    bg_color: p.bg_canvas,
                    accent_color: p.accent,
                    accent_text_color: p.accent_text,
                    aspect_overrides: &self.doc_aspect_overrides,
                    page_textures: &self.doc_page_textures,
                    thumb_textures: &self.doc_thumb_view_map,
                    search_hits: &self.doc_search_hits,
                    active_search_hit: self.doc_search_current,
                    prev_chapter_label: if self.is_active_file_in_tracked_library() {
                        self.prev_chapter_entry().map(|e| e.title.as_str())
                    } else {
                        None
                    },
                    next_chapter_label: if self.is_active_file_in_tracked_library() {
                        self.next_chapter_entry().map(|e| e.title.as_str())
                    } else {
                        None
                    },
                    current_chapter_label: if self.is_active_file_in_tracked_library() {
                        self.current_chapter_entry().map(|e| e.title.as_str())
                    } else {
                        None
                    },
                    has_library: self.is_active_file_in_tracked_library()
                        && self.library_items.len() > 1,
                    endless_mode: self.is_desktop_endless_active(),
                    endless_next_page_count: self
                        .endless_next
                        .as_ref()
                        .map(|n| n.page_count)
                        .unwrap_or(0),
                    endless_next_default_aspect: self
                        .endless_next
                        .as_ref()
                        .map(|n| n.default_aspect)
                        .unwrap_or(0.7),
                    endless_next_aspect_overrides: self
                        .endless_next
                        .as_ref()
                        .map(|n| &n.aspect_overrides),
                    endless_next_textures: self
                        .endless_next
                        .as_ref()
                        .map(|n| &n.page_textures),
                    endless_next_divider_label: endless_div_lbl,
                })
            }
            ActiveContentType::Image => {
                let surface = if self.compare_original {
                    self.base_surface.as_ref().or(self.active_surface.as_ref())
                } else {
                    self.active_surface.as_ref()
                };
                let ocr_blocks = if self.mode == AppMode::OcrInspector {
                    self.ocr_result.as_ref().map(|r| r.blocks.as_slice())
                } else {
                    None
                };
                let selected_words = if self.mode == AppMode::OcrInspector {
                    Some(&self.selected_ocr_words)
                } else {
                    None
                };
                Element::from(InteractiveViewport {
                    primary_handle: surface.map(|s| s.handle.clone()),
                    img_width: surface.map(|s| s.width).unwrap_or(1),
                    img_height: surface.map(|s| s.height).unwrap_or(1),
                    zoom_mode: self.zoom_mode,
                    zoom_scale: self.zoom_scale,
                    pan_x: self.pan_x,
                    pan_y: self.pan_y,
                    is_fullscreen: self.is_fullscreen,
                    bg_color: p.bg_canvas,
                    accent_color: p.accent,
                    crop_enabled: self.mode == AppMode::ImageEditor
                        && self.crop_overlay_enabled
                        && !self.compare_original,
                    crop_aspect: self.crop_aspect,
                    crop_rect_px: self.interactive_crop_rect,
                    ocr_blocks,
                    selected_ocr_words: selected_words,
                })
            }
            ActiveContentType::None => self.view_home_main(),
        }
    }

    /// Borderless Apple/Panels-style Appearance, Typography & LAN Manga Server sheet (`Ctrl+Alt+S`).
    fn view_settings_modal(&self, p: UiPalette) -> Element<'_, Message> {
        let [r, g, b] = self.config.accent_rgb;
        let hex_label = format!("#{:02X}{:02X}{:02X}", r, g, b);

        let seg_style = |active: bool| {
            move |_theme: &iced::Theme, status: button::Status| {
                let bg = if active {
                    p.bg_selected
                } else if matches!(status, button::Status::Hovered) {
                    p.bg_card_hover
                } else {
                    Color::TRANSPARENT
                };
                button::Style {
                    background: Some(Background::Color(bg)),
                    text_color: if active { p.text_primary } else { p.text_muted },
                    border: Border {
                        color: Color::TRANSPARENT,
                        width: 0.0,
                        radius: 8.0.into(),
                    },
                    ..Default::default()
                }
            }
        };

        let theme_row = UiThemePreset::ALL
            .into_iter()
            .fold(row![].spacing(4), |row_acc, preset| {
                let active = self.config.ui_theme == preset;
                row_acc.push(
                    button(
                        self.txt_med(preset.label())
                            .size(12)
                            .width(Length::Fill)
                            .align_x(iced::alignment::Horizontal::Center),
                    )
                    .width(Length::Fill)
                    .padding([7, 4])
                    .style(seg_style(active))
                    .on_press(Message::SetUiTheme(preset)),
                )
            });

        let font_row = UiFontStyle::ALL
            .into_iter()
            .fold(row![].spacing(4), |row_acc, fs| {
                let active = self.config.font_style == fs;
                let preview_font = crate::theme::font_set_for(fs).bold;
                row_acc.push(
                    button(
                        u_text_font(fs.label(), preview_font)
                            .size(12)
                            .width(Length::Fill)
                            .align_x(iced::alignment::Horizontal::Center),
                    )
                    .width(Length::Fill)
                    .padding([7, 6])
                    .style(seg_style(active))
                    .on_press(Message::SetFontStyle(fs)),
                )
            });

        let default_grid_filter_row = aether_core::DefaultGridFilter::ALL
            .into_iter()
            .fold(row![].spacing(4), |row_acc, mode| {
                let active = self.config.default_grid_filter == mode;
                row_acc.push(
                    button(
                        self.txt_med(mode.label())
                            .size(12)
                            .width(Length::Fill)
                            .align_x(iced::alignment::Horizontal::Center),
                    )
                    .width(Length::Fill)
                    .padding([7, 6])
                    .style(seg_style(active))
                    .on_press(Message::SetDefaultGridFilter(mode)),
                )
            });

        let swatch_row = ACCENT_SWATCHES
            .into_iter()
            .fold(row![].spacing(8), |row_acc, (name, rgb)| {
                let is_cur = self.config.accent_rgb == rgb;
                let col = Color::from_rgb8(rgb[0], rgb[1], rgb[2]);
                row_acc.push(tip(
                    button(container(row![]).width(Length::Fixed(24.0)).height(Length::Fixed(24.0)))
                        .padding(0)
                        .style(move |_theme, _status| button::Style {
                            background: Some(Background::Color(col)),
                            border: Border {
                                color: if is_cur {
                                    Color::WHITE
                                } else {
                                    Color::TRANSPARENT
                                },
                                width: if is_cur { 2.5 } else { 0.0 },
                                radius: 12.0.into(),
                            },
                            ..Default::default()
                        })
                        .on_press(Message::SetAccentRgb(rgb)),
                    name,
                    tooltip::Position::Top,
                ))
            });

        let preview_swatch = container(row![])
            .width(Length::Fixed(28.0))
            .height(Length::Fixed(18.0))
            .style(move |_| container::Style {
                background: Some(Background::Color(p.accent)),
                border: Border {
                    color: Color::TRANSPARENT,
                    width: 0.0,
                    radius: 6.0.into(),
                },
                ..Default::default()
            });

        let picker = ColorPicker {
            hue: self.accent_hsv.0,
            sat: self.accent_hsv.1,
            val: self.accent_hsv.2,
        };

        let server_badge_color = if self.manga_server_running {
            Color::from_rgb8(48, 209, 88)
        } else {
            p.text_muted
        };
        let port_presets = crate::server::UNCOMMON_PORT_PRESETS
            .into_iter()
            .fold(row![].spacing(4), |acc, pt| {
                let active = self.config.manga_server_port == pt;
                acc.push(
                    button(self.txt_med(format!(":{pt}")).size(11))
                        .padding([5, 8])
                        .style(seg_style(active))
                        .on_press(Message::SetMangaServerPort(pt)),
                )
            });

        let autostart_row = ServerAutoStart::ALL
            .into_iter()
            .fold(row![].spacing(4), |acc, mode| {
                let active = self.config.manga_server_autostart == mode;
                acc.push(
                    button(
                        self.txt_med(mode.label())
                            .size(11)
                            .width(Length::Fill)
                            .align_x(iced::alignment::Horizontal::Center),
                    )
                    .width(Length::Fill)
                    .padding([6, 4])
                    .style(seg_style(active))
                    .on_press(Message::SetServerAutoStart(mode)),
                )
            });

        let srv_btn_style = move |_t: &iced::Theme, status: button::Status| button::Style {
            background: Some(Background::Color(if matches!(status, button::Status::Hovered) {
                p.bg_selected
            } else {
                p.bg_card_hover
            })),
            text_color: p.text_primary,
            border: Border {
                radius: 8.0.into(),
                ..Default::default()
            },
            ..Default::default()
        };

        let mut server_col = column![
            row![
                container(row![])
                    .width(Length::Fixed(8.0))
                    .height(Length::Fixed(8.0))
                    .style(move |_| container::Style {
                        background: Some(Background::Color(server_badge_color)),
                        border: Border {
                            radius: 4.0.into(),
                            ..Default::default()
                        },
                        ..Default::default()
                    }),
                self.txt_semi(if self.manga_server_running {
                    "Manga LAN Server · Running"
                } else {
                    "Manga LAN Server · Off"
                })
                .size(13)
                .color(p.text_primary),
                horizontal_space(),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            row![
                if self.manga_server_running {
                    button(
                        self.txt_med("Stop")
                            .size(12)
                            .color(Color::from_rgb8(255, 105, 97)),
                    )
                    .padding([6, 12])
                    .style(srv_btn_style)
                    .on_press(Message::StopMangaServer)
                } else {
                    button(self.txt_med("Start").size(12).color(p.accent))
                        .padding([6, 12])
                        .style(srv_btn_style)
                        .on_press(Message::ToggleMangaServer)
                },
                button(self.txt_med("Restart").size(12).color(p.text_primary))
                    .padding([6, 12])
                    .style(srv_btn_style)
                    .on_press(Message::RestartMangaServer),
                button(
                    self.txt_med("Clear Port")
                        .size(12)
                        .color(Color::from_rgb8(255, 159, 10)),
                )
                .padding([6, 12])
                .style(srv_btn_style)
                .on_press(Message::ClearMangaServerPort),
                button(self.txt_med("Free Port").size(12).color(p.accent))
                    .padding([6, 10])
                    .style(srv_btn_style)
                    .on_press(Message::PickFreeMangaServerPort),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
            column![
                self.txt("Auto-Start").size(11).color(p.text_muted),
                autostart_row,
            ]
            .spacing(6),
            column![
                row![
                    self.txt("Port (Uncommon)").size(11).color(p.text_muted),
                    horizontal_space(),
                    self.txt_med(format!(":{}", self.config.manga_server_port))
                        .size(11)
                        .color(p.text_primary),
                ],
                port_presets,
            ]
            .spacing(6),
            row![
                self.txt(&self.manga_server_url)
                    .size(12)
                    .color(if self.manga_server_running { p.accent } else { p.text_muted }),
                horizontal_space(),
                button(self.txt_med("Copy URL").size(11).color(p.accent))
                    .padding([5, 10])
                    .style(icon_button_style(p))
                    .on_press(Message::CopyMangaServerUrl),
            ]
            .align_y(Alignment::Center),
        ]
        .spacing(10);

        if let Some(note) = &self.manga_server_notice {
            server_col = server_col.push(
                self.txt(note)
                    .size(11)
                    .color(Color::from_rgb8(48, 209, 88)),
            );
        }
        if let Some(err) = &self.manga_server_error {
            server_col = server_col.push(
                self.txt(format!("Error: {}", err))
                    .size(11)
                    .color(Color::from_rgb8(255, 105, 97)),
            );
        }

        let section_box_style = move |_: &iced::Theme| container::Style {
            background: Some(Background::Color(if p.is_light {
                Color::from_rgb8(242, 242, 247)
            } else {
                Color::from_rgb8(28, 28, 30)
            })),
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: 12.0.into(),
            },
            ..Default::default()
        };

        let sheet_bg = if p.is_light {
            Color::WHITE
        } else {
            Color::from_rgb8(20, 20, 22)
        };

        let bg_fit_row = HomeBgFitMode::ALL
            .into_iter()
            .fold(row![].spacing(4), |acc, fm| {
                let active = self.config.home_bg_fit == fm;
                acc.push(
                    button(
                        self.txt_med(fm.label())
                            .size(11)
                            .width(Length::Fill)
                            .align_x(iced::alignment::Horizontal::Center),
                    )
                    .width(Length::Fill)
                    .padding([6, 4])
                    .style(seg_style(active))
                    .on_press(Message::SetHomeBgFit(fm)),
                )
            });

        let [cx, cy, cw, ch] = self.config.home_bg_crop;
        let bg_name = self
            .config
            .home_bg_image_path
            .as_ref()
            .and_then(|p| p.file_name())
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "None".into());

        let mut bg_section = column![
            row![
                icon(IconKind::Image, 15.0),
                self.txt_med("Home Background").size(12).color(p.text_muted),
                horizontal_space(),
                self.txt(bg_name).size(11).color(p.text_muted),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
            row![
                button(self.txt_med("Choose Image").size(12).color(p.accent))
                    .padding([6, 12])
                    .style(srv_btn_style)
                    .on_press(Message::ChooseHomeBgImage),
                button(self.txt_med("Clear").size(12).color(p.text_muted))
                    .padding([6, 12])
                    .style(srv_btn_style)
                    .on_press(Message::ClearHomeBgImage),
                horizontal_space(),
                button(
                    self.txt_med(if self.config.sync_home_bg_to_web {
                        "Sync to Web: ON"
                    } else {
                        "Sync to Web: OFF"
                    })
                    .size(11)
                    .color(if self.config.sync_home_bg_to_web {
                        p.accent
                    } else {
                        p.text_muted
                    }),
                )
                .padding([6, 10])
                .style(srv_btn_style)
                .on_press(Message::SetSyncHomeBgToWeb(!self.config.sync_home_bg_to_web)),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        ]
        .spacing(8);

        if let Some((_, _, bg_h)) = &self.home_bg_handle {
            let dim = self.config.home_bg_dim.clamp(0.0, 0.95);
            let fit = match self.config.home_bg_fit {
                HomeBgFitMode::AutoFit => iced::ContentFit::Cover,
                HomeBgFitMode::Contain => iced::ContentFit::Contain,
                HomeBgFitMode::Fill => iced::ContentFit::Fill,
            };
            bg_section = bg_section
                .push(
                    container(
                        Stack::new()
                            .push(
                                iced::widget::image(bg_h.clone())
                                    .width(Length::Fill)
                                    .height(Length::Fixed(92.0))
                                    .content_fit(fit),
                            )
                            .push(
                                container(row![])
                                    .width(Length::Fill)
                                    .height(Length::Fixed(92.0))
                                    .style(move |_| container::Style {
                                        background: Some(Background::Color(Color::from_rgba(
                                            0.0, 0.0, 0.0, dim,
                                        ))),
                                        ..Default::default()
                                    }),
                            ),
                    )
                    .width(Length::Fill)
                    .height(Length::Fixed(92.0))
                    .clip(true)
                    .style(|_| container::Style {
                        background: Some(Background::Color(Color::BLACK)),
                        border: Border {
                            radius: 10.0.into(),
                            ..Default::default()
                        },
                        ..Default::default()
                    }),
                )
                .push(bg_fit_row)
                .push(
                    row![
                        self.txt(format!("Blur {:.0}", self.config.home_bg_blur))
                            .size(11)
                            .color(p.text_muted)
                            .width(Length::Fixed(58.0)),
                        slider(0.0_f32..=30.0_f32, self.config.home_bg_blur, Message::SetHomeBgBlur)
                            .step(1.0_f32)
                            .width(Length::Fill),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                )
                .push(
                    row![
                        self.txt(format!("Dim {:.0}%", self.config.home_bg_dim * 100.0))
                            .size(11)
                            .color(p.text_muted)
                            .width(Length::Fixed(58.0)),
                        slider(0.0_f32..=0.95_f32, self.config.home_bg_dim, Message::SetHomeBgDim)
                            .step(0.01_f32)
                            .width(Length::Fill),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                )
                .push(
                    row![
                        self.txt(format!("Crop X {:.0}%", cx * 100.0))
                            .size(11)
                            .color(p.text_muted)
                            .width(Length::Fixed(72.0)),
                        slider(0.0_f32..=0.9_f32, cx, Message::SetHomeBgCropX)
                            .step(0.02_f32)
                            .width(Length::Fill),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                )
                .push(
                    row![
                        self.txt(format!("Crop Y {:.0}%", cy * 100.0))
                            .size(11)
                            .color(p.text_muted)
                            .width(Length::Fixed(72.0)),
                        slider(0.0_f32..=0.9_f32, cy, Message::SetHomeBgCropY)
                            .step(0.02_f32)
                            .width(Length::Fill),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                )
                .push(
                    row![
                        self.txt(format!("Crop W {:.0}%", cw * 100.0))
                            .size(11)
                            .color(p.text_muted)
                            .width(Length::Fixed(72.0)),
                        slider(0.2_f32..=1.0_f32, cw, Message::SetHomeBgCropW)
                            .step(0.02_f32)
                            .width(Length::Fill),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                )
                .push(
                    row![
                        self.txt(format!("Crop H {:.0}%", ch * 100.0))
                            .size(11)
                            .color(p.text_muted)
                            .width(Length::Fixed(72.0)),
                        slider(0.2_f32..=1.0_f32, ch, Message::SetHomeBgCropH)
                            .step(0.02_f32)
                            .width(Length::Fill),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                )
                .push(
                    row![
                        horizontal_space(),
                        button(self.txt_med("Reset Crop").size(11).color(p.accent))
                            .padding([4, 10])
                            .style(icon_button_style(p))
                            .on_press(Message::ResetHomeBgCrop),
                    ],
                );
        }

        let find_installed = aether_core::find_config_file()
            .map(|cf| cf.is_file())
            .unwrap_or(false);
        let mut roots_col = column![
            row![
                icon(IconKind::OpenFolder, 15.0),
                self.txt_med(if find_installed {
                    "Library Root Folders (Synced with Find)"
                } else {
                    "Library Root Folders (Standalone)"
                })
                .size(12)
                .color(p.text_muted),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
            self.txt("Parent folders containing multiple Manga or Novels works. Single works can be added directly from the sidebar.")
                .size(11)
                .color(p.text_muted),
            row![
                button(self.txt_med("+ Manga Root").size(11).color(p.accent))
                    .padding([6, 10])
                    .style(srv_btn_style)
                    .on_press(Message::AddMangaRootFolder),
                button(self.txt_med("+ Novels Root").size(11).color(p.accent))
                    .padding([6, 10])
                    .style(srv_btn_style)
                    .on_press(Message::AddNovelRootFolder),
            ]
            .spacing(6),
        ]
        .spacing(7);

        for r_path in self.all_manga_roots() {
            let is_local = self.config.manga_root_folders.iter().any(|x| x == &r_path);
            let is_find = self.find_manga_roots.iter().any(|x| x == &r_path);
            let label = format!(
                "Manga · {}",
                r_path
                    .file_name()
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or_else(|| r_path.to_string_lossy().to_string())
            );
            let mut rr = row![
                self.txt_med(label).size(11).color(p.text_primary),
                horizontal_space(),
                self.txt(if is_find { "Find" } else { "Local" })
                    .size(10)
                    .color(p.text_muted),
            ]
            .spacing(6)
            .align_y(Alignment::Center);
            if is_local {
                rr = rr.push(
                    button(icon(IconKind::Close, 11.0))
                        .padding([3, 6])
                        .style(icon_button_style(p))
                        .on_press(Message::RemoveMangaRootFolder(r_path)),
                );
            }
            roots_col = roots_col.push(rr);
        }
        for r_path in self.all_novel_roots() {
            let is_local = self.config.novel_root_folders.iter().any(|x| x == &r_path);
            let is_find = self.find_novel_roots.iter().any(|x| x == &r_path);
            let label = format!(
                "Novels · {}",
                r_path
                    .file_name()
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or_else(|| r_path.to_string_lossy().to_string())
            );
            let mut rr = row![
                self.txt_med(label).size(11).color(p.text_primary),
                horizontal_space(),
                self.txt(if is_find { "Find" } else { "Local" })
                    .size(10)
                    .color(p.text_muted),
            ]
            .spacing(6)
            .align_y(Alignment::Center);
            if is_local {
                rr = rr.push(
                    button(icon(IconKind::Close, 11.0))
                        .padding([3, 6])
                        .style(icon_button_style(p))
                        .on_press(Message::RemoveNovelRootFolder(r_path)),
                );
            }
            roots_col = roots_col.push(rr);
        }

        let find_cfg_now = aether_core::load_find_manga_config();
        let mig_roots = aether_core::discover_migration_roots(
            &self.config,
            &self.tracker,
            &find_cfg_now,
        );
        let mut mig_col = column![
            row![
                icon(IconKind::Refresh, 15.0),
                self.txt_med("Progress Migration").size(12).color(p.text_muted),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
            self.txt("Relocate a moved drive or parent folder safely without losing progress. Backups are created automatically.")
                .size(11)
                .color(p.text_muted),
        ]
        .spacing(7);
        if mig_roots.is_empty() {
            mig_col = mig_col.push(
                self.txt("No tracked folders yet.")
                    .size(11)
                    .color(p.text_muted),
            );
        } else {
            for mr in mig_roots {
                let name = mr
                    .old_path
                    .file_name()
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or_else(|| mr.old_path.to_string_lossy().to_string());
                let status_col = if mr.exists {
                    Color::from_rgb8(48, 209, 88)
                } else {
                    Color::from_rgb8(255, 159, 10)
                };
                let status_lbl = if mr.exists { "Found" } else { "Missing" };
                mig_col = mig_col.push(
                    row![
                        column![
                            row![
                                self.txt_med(format!("{} · {}", mr.kind_label, name))
                                    .size(11)
                                    .color(p.text_primary),
                                self.txt_med(status_lbl).size(10).color(status_col),
                            ]
                            .spacing(6)
                            .align_y(Alignment::Center),
                            self.txt(format!(
                                "{} ({} ch)",
                                mr.old_path.to_string_lossy(),
                                mr.tracked_chapters
                            ))
                            .size(10)
                            .color(p.text_muted),
                        ]
                        .spacing(2)
                        .width(Length::Fill),
                        button(self.txt_med("Relocate...").size(11).color(p.accent))
                            .padding([5, 10])
                            .style(srv_btn_style)
                            .on_press(Message::StartMigrateRoot(mr.old_path)),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                );
            }
        }
        if let Some(msg) = &self.migration_status {
            mig_col = mig_col.push(
                self.txt_med(msg)
                    .size(11)
                    .color(Color::from_rgb8(48, 209, 88)),
            );
        }

        let mut hidden_col = column![
            row![
                icon(IconKind::Library, 15.0),
                self.txt_med(format!("Hidden Items ({})", self.find_hidden.len()))
                    .size(12)
                    .color(p.text_muted),
                horizontal_space(),
                button(self.txt_med("Unhide All").size(11).color(p.accent))
                    .padding([4, 9])
                    .style(srv_btn_style)
                    .on_press(Message::UnhideAllPaths),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        ]
        .spacing(6);
        if self.find_hidden.is_empty() {
            hidden_col = hidden_col.push(
                self.txt("No hidden series or chapters.")
                    .size(11)
                    .color(p.text_muted),
            );
        } else {
            let mut sorted_hid: Vec<String> = self.find_hidden.iter().cloned().collect();
            sorted_hid.sort();
            for hp in sorted_hid.into_iter().take(40) {
                let pb = std::path::PathBuf::from(&hp);
                let name = pb
                    .file_name()
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or_else(|| hp.clone());
                hidden_col = hidden_col.push(
                    row![
                        self.txt(name).size(11).color(p.text_primary),
                        horizontal_space(),
                        button(self.txt_med("Unhide").size(11).color(p.accent))
                            .padding([4, 9])
                            .style(srv_btn_style)
                            .on_press(Message::UnhidePath(pb)),
                    ]
                    .align_y(Alignment::Center),
                );
            }
        }

        let modal_w = (self.window_width - 48.0).clamp(360.0, 540.0);
        let modal_body_h = (self.window_height - 170.0).clamp(260.0, 560.0);

        let modal_card = container(
            column![
                row![
                    self.txt_bold("Settings").size(24).color(p.text_primary),
                    horizontal_space(),
                    button(icon(IconKind::Close, 16.0))
                        .padding([6, 8])
                        .style(icon_button_style(p))
                        .on_press(Message::ToggleSettingsModal),
                ]
                .align_y(Alignment::Center),
                scrollable(
                    column![
                        container(
                            column![
                                self.txt_med("Theme").size(12).color(p.text_muted),
                                theme_row,
                            ]
                            .spacing(8),
                        )
                        .padding(12)
                        .width(Length::Fill)
                        .style(section_box_style),
                        container(
                            column![
                                self.txt_med("Typography").size(12).color(p.text_muted),
                                font_row,
                            ]
                            .spacing(8),
                        )
                        .padding(12)
                        .width(Length::Fill)
                        .style(section_box_style),
                        container(
                            column![
                                self.txt_med("Default Grid View").size(12).color(p.text_muted),
                                default_grid_filter_row,
                            ]
                            .spacing(8),
                        )
                        .padding(12)
                        .width(Length::Fill)
                        .style(section_box_style),
                        container(
                            column![
                                self.txt_med("Reading").size(12).color(p.text_muted),
                                row![
                                    button(
                                        self.txt_med("Standard Chapters")
                                            .size(12)
                                            .width(Length::Fill)
                                            .align_x(iced::alignment::Horizontal::Center),
                                    )
                                    .width(Length::Fill)
                                    .padding([7, 6])
                                    .style(seg_style(!self.config.endless_reading))
                                    .on_press(Message::SetEndlessReading(false)),
                                    button(
                                        self.txt_med("Endless Reading")
                                            .size(12)
                                            .width(Length::Fill)
                                            .align_x(iced::alignment::Horizontal::Center),
                                    )
                                    .width(Length::Fill)
                                    .padding([7, 6])
                                    .style(seg_style(self.config.endless_reading))
                                    .on_press(Message::SetEndlessReading(true)),
                                ]
                                .spacing(4),
                                self.txt("Seamlessly continues into the next chapter in the background while keeping chapters separate.")
                                    .size(10)
                                    .color(p.text_muted),
                            ]
                            .spacing(8),
                        )
                        .padding(12)
                        .width(Length::Fill)
                        .style(section_box_style),
                        container({
                            let mut hcol = column![
                                self.txt_med(format!(
                                    "History Backup ({} entries)",
                                    self.tracker.history.len()
                                ))
                                .size(12)
                                .color(p.text_muted),
                                row![
                                    button(self.txt_med("Export History").size(12).color(p.accent))
                                        .padding([7, 14])
                                        .style(srv_btn_style)
                                        .on_press(Message::ExportHistoryRequested),
                                    button(self.txt_med("Import History").size(12).color(p.text_primary))
                                        .padding([7, 14])
                                        .style(srv_btn_style)
                                        .on_press(Message::ImportHistoryRequested),
                                ]
                                .spacing(8),
                            ]
                            .spacing(8);
                            if let Some(note) = &self.history_io_status {
                                hcol = hcol.push(
                                    self.txt(note)
                                        .size(11)
                                        .color(Color::from_rgb8(48, 209, 88)),
                                );
                            }
                            hcol
                        })
                        .padding(12)
                        .width(Length::Fill)
                        .style(section_box_style),
                        container(roots_col)
                            .padding(12)
                            .width(Length::Fill)
                            .style(section_box_style),
                        container(mig_col)
                            .padding(12)
                            .width(Length::Fill)
                            .style(section_box_style),
                        container(hidden_col)
                            .padding(12)
                            .width(Length::Fill)
                            .style(section_box_style),
                        container(bg_section)
                            .padding(12)
                            .width(Length::Fill)
                            .style(section_box_style),
                        container(
                            column![
                                row![
                                    self.txt_med("Accent Color").size(12).color(p.text_muted),
                                    horizontal_space(),
                                    preview_swatch,
                                    self.txt_med(hex_label).size(12).color(p.text_primary),
                                ]
                                .spacing(8)
                                .align_y(Alignment::Center),
                                swatch_row,
                                Element::from(picker),
                                row![
                                    self.txt(format!("R {}", r)).size(11).color(p.text_muted).width(Length::Fixed(42.0)),
                                    slider(0..=255, r, Message::SetAccentR).width(Length::Fill),
                                ]
                                .spacing(8)
                                .align_y(Alignment::Center),
                                row![
                                    self.txt(format!("G {}", g)).size(11).color(p.text_muted).width(Length::Fixed(42.0)),
                                    slider(0..=255, g, Message::SetAccentG).width(Length::Fill),
                                ]
                                .spacing(8)
                                .align_y(Alignment::Center),
                                row![
                                    self.txt(format!("B {}", b)).size(11).color(p.text_muted).width(Length::Fixed(42.0)),
                                    slider(0..=255, b, Message::SetAccentB).width(Length::Fill),
                                ]
                                .spacing(8)
                                .align_y(Alignment::Center),
                            ]
                            .spacing(9),
                        )
                        .padding(12)
                        .width(Length::Fill)
                        .style(section_box_style),
                        container(server_col)
                            .padding(12)
                            .width(Length::Fill)
                            .style(section_box_style),
                    ]
                    .spacing(12)
                )
                .height(Length::Fixed(modal_body_h)),
                row![
                    button(self.txt_med("Reset").size(13).color(p.text_muted))
                        .padding([8, 16])
                        .style(pill_button_style(p))
                        .on_press(Message::ResetAppearance),
                    horizontal_space(),
                    button(self.txt_semi("Done").size(13).color(p.accent_text))
                        .padding([8, 22])
                        .style(move |_t, status| button::Style {
                            background: Some(Background::Color(if matches!(status, button::Status::Hovered) {
                                p.accent_hover
                            } else {
                                p.accent
                            })),
                            text_color: p.accent_text,
                            border: Border {
                                radius: 10.0.into(),
                                ..Default::default()
                            },
                            ..Default::default()
                        })
                        .on_press(Message::ToggleSettingsModal),
                ]
                .align_y(Alignment::Center),
            ]
            .spacing(14),
        )
        .width(Length::Fixed(modal_w))
        .padding(20)
        .style(move |_| container::Style {
            background: Some(Background::Color(sheet_bg)),
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: 18.0.into(),
            },
            shadow: Shadow {
                color: Color::from_rgba(0.0, 0.0, 0.0, 0.65),
                offset: Vector::new(0.0, 18.0),
                blur_radius: 42.0,
            },
            ..Default::default()
        });

        let backdrop = iced::widget::opaque(
            iced::widget::mouse_area(
                container(row![])
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .style(|_| container::Style {
                        background: Some(Background::Color(Color::from_rgba(0.0, 0.0, 0.0, 0.72))),
                        ..Default::default()
                    }),
            )
            .on_press(Message::ToggleSettingsModal)
            .on_right_press(Message::ToggleSettingsModal),
        );

        let centered_card = container(iced::widget::opaque(modal_card))
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill);

        Stack::new()
            .push(backdrop)
            .push(centered_card)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }

    fn view_context_menu_overlay(
        &self,
        p: UiPalette,
        menu: &crate::app::messages::ContextMenuState,
    ) -> Element<'_, Message> {
        let menu_w = 232.0;
        let menu_item = |label: String, danger: bool, msg: Message| {
            button(
                self.txt_med(label)
                    .size(13)
                    .color(if danger {
                        Color::from_rgb8(255, 105, 97)
                    } else {
                        p.text_primary
                    }),
            )
            .width(Length::Fill)
            .padding([9, 12])
            .style(move |_t, status| button::Style {
                background: if matches!(status, button::Status::Hovered) {
                    Some(Background::Color(p.bg_selected))
                } else {
                    None
                },
                text_color: p.text_primary,
                border: Border {
                    radius: 7.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            })
            .on_press(msg)
        };

        // Zero spacing between menu items + 100% solid opaque menu card so ZERO pixels leak behind!
        let mut items = Column::new().spacing(0);
        match &menu.target {
            ContextMenuTarget::Series(folder_path) => {
                let canon_p = std::fs::canonicalize(folder_path)
                    .unwrap_or_else(|_| folder_path.clone());
                let canon = canon_p.to_string_lossy().to_string();
                let is_fav = self.find_favorites.contains(&canon);
                let is_pin = self.tracker.is_folder_pinned(folder_path);
                let is_single_manga = self
                    .config
                    .manga_work_folders
                    .iter()
                    .any(|w| std::fs::canonicalize(w).unwrap_or_else(|_| w.clone()) == canon_p);
                let is_single_novel = self
                    .config
                    .novel_work_folders
                    .iter()
                    .any(|w| std::fs::canonicalize(w).unwrap_or_else(|_| w.clone()) == canon_p);
                items = items
                    .push(menu_item(
                        "Open Series".into(),
                        false,
                        Message::OpenTrackedSeries {
                            folder_path: folder_path.clone(),
                            resume_directly: false,
                        },
                    ))
                    .push(menu_item(
                        if is_fav {
                            "Remove from Favorites".into()
                        } else {
                            "Add to Favorites".into()
                        },
                        false,
                        Message::ContextToggleFavorite(folder_path.clone()),
                    ))
                    .push(menu_item(
                        if is_pin {
                            "Unpin from Sidebar".into()
                        } else {
                            "Pin to Sidebar".into()
                        },
                        false,
                        Message::TogglePinFolder(folder_path.clone()),
                    ))
                    .push(menu_item(
                        "Open in File Manager".into(),
                        false,
                        Message::ContextOpenInFileManager(folder_path.clone()),
                    ));
                if is_single_novel {
                    items = items.push(menu_item(
                        "Remove from Library".into(),
                        true,
                        Message::RemoveNovelWork(folder_path.clone()),
                    ));
                } else if is_single_manga {
                    items = items.push(menu_item(
                        "Remove from Library".into(),
                        true,
                        Message::RemoveMangaWork(folder_path.clone()),
                    ));
                }
                let is_archived = self.is_folder_archived(folder_path);
                items = items.push(menu_item(
                    if is_archived {
                        "Unarchive Series".into()
                    } else {
                        "Archive Series".into()
                    },
                    false,
                    Message::ToggleArchiveFolder(folder_path.clone()),
                ));
                items = items.push(menu_item(
                    "Hide Series".into(),
                    true,
                    Message::ContextHidePaths(vec![folder_path.clone()]),
                ));
            }
            ContextMenuTarget::HomeChapter {
                folder_path,
                chapter_path,
                title: _,
                completed: hint_completed,
            } => {
                let canon = std::fs::canonicalize(chapter_path)
                    .unwrap_or_else(|_| chapter_path.clone())
                    .to_string_lossy()
                    .to_string();
                let is_fav = self.find_favorites.contains(&canon);
                let live_prog = self.tracker.chapter_progress(folder_path, chapter_path);
                let is_completed = live_prog.map(|c| c.completed).unwrap_or(*hint_completed);
                let is_in_progress = live_prog
                    .map(|c| !c.completed && (c.page > 0 || c.total_pages > 0))
                    .unwrap_or(false);

                items = items
                    .push(menu_item(
                        "Open".into(),
                        false,
                        Message::OpenChapterDirect {
                            folder_path: folder_path.clone(),
                            chapter_path: chapter_path.clone(),
                        },
                    ))
                    .push(menu_item(
                        "Open Series".into(),
                        false,
                        Message::OpenTrackedSeries {
                            folder_path: folder_path.clone(),
                            resume_directly: false,
                        },
                    ));

                if is_completed {
                    items = items.push(menu_item(
                        "Mark as Unread".into(),
                        false,
                        Message::ContextMarkPathRead {
                            folder_path: folder_path.clone(),
                            chapter_path: chapter_path.clone(),
                            completed: false,
                        },
                    ));
                } else {
                    items = items.push(menu_item(
                        "Mark as Read".into(),
                        false,
                        Message::ContextMarkPathRead {
                            folder_path: folder_path.clone(),
                            chapter_path: chapter_path.clone(),
                            completed: true,
                        },
                    ));
                    if is_in_progress {
                        items = items.push(menu_item(
                            "Mark as Unread".into(),
                            false,
                            Message::ContextMarkPathRead {
                                folder_path: folder_path.clone(),
                                chapter_path: chapter_path.clone(),
                                completed: false,
                            },
                        ));
                    }
                }

                items = items.push(menu_item(
                    if is_fav {
                        "Remove from Favorites".into()
                    } else {
                        "Add to Favorites".into()
                    },
                    false,
                    Message::ContextToggleFavorite(chapter_path.clone()),
                ));
                let is_doc_ext = matches!(
                    chapter_path
                        .extension()
                        .and_then(|e| e.to_str())
                        .map(|s| s.to_ascii_lowercase())
                        .as_deref(),
                    Some("pdf") | Some("cbz")
                );
                if is_doc_ext && self.is_path_under_novel_roots(chapter_path) {
                    if crate::app::dark_mode_jobs::has_valid_dark_mode_backup(chapter_path) {
                        items = items.push(menu_item(
                            "Restore Light Mode".into(),
                            false,
                            Message::RestoreNovelLightMode(chapter_path.clone()),
                        ));
                    } else {
                        items = items.push(menu_item(
                            "Make Dark Mode".into(),
                            false,
                            Message::StartNovelDarkModeConvert(chapter_path.clone()),
                        ));
                    }
                }
                items = items
                    .push(menu_item(
                        "Open in File Manager".into(),
                        false,
                        Message::ContextOpenInFileManager(chapter_path.clone()),
                    ))
                    .push(menu_item(
                        "Hide".into(),
                        false,
                        Message::ContextHidePaths(vec![chapter_path.clone()]),
                    ))
                    .push(menu_item(
                        "Delete".into(),
                        true,
                        Message::ContextDeleteChapters(vec![chapter_path.clone()]),
                    ));
            }
            ContextMenuTarget::Chapter(idx) => {
                if let Some(entry) = self.library_items.get(*idx) {
                    if entry.kind == crate::app::messages::LibraryItemKind::SubFolder {
                        items = items
                            .push(menu_item(
                                "Open Folder".into(),
                                false,
                                Message::OpenLibraryItem(*idx),
                            ))
                            .push(menu_item(
                                "Open in File Manager".into(),
                                false,
                                Message::ContextOpenInFileManager(entry.path.clone()),
                            ))
                            .push(menu_item(
                                "Hide Folder".into(),
                                true,
                                Message::ContextHidePaths(vec![entry.path.clone()]),
                            ));
                    } else {
                        let canon = std::fs::canonicalize(&entry.path)
                            .unwrap_or_else(|_| entry.path.clone())
                            .to_string_lossy()
                            .to_string();
                        let is_fav = self.find_favorites.contains(&canon);
                        let is_in_progress = !entry.completed
                            && entry.saved_page.map(|pg| pg > 0).unwrap_or(false);
                        items = items.push(menu_item(
                            "Open Chapter".into(),
                            false,
                            Message::OpenLibraryItem(*idx),
                        ));
                        if entry.completed {
                            items = items.push(menu_item(
                                "Mark as Unread".into(),
                                false,
                                Message::ContextMarkChapterRead {
                                    entry_index: *idx,
                                    completed: false,
                                },
                            ));
                        } else {
                            items = items.push(menu_item(
                                "Mark as Read".into(),
                                false,
                                Message::ContextMarkChapterRead {
                                    entry_index: *idx,
                                    completed: true,
                                },
                            ));
                            if is_in_progress {
                                items = items.push(menu_item(
                                    "Mark as Unread".into(),
                                    false,
                                    Message::ContextMarkChapterRead {
                                        entry_index: *idx,
                                        completed: false,
                                    },
                                ));
                            }
                        }
                        items = items.push(menu_item(
                            if is_fav {
                                "Remove from Favorites".into()
                            } else {
                                "Add to Favorites".into()
                            },
                            false,
                            Message::ContextToggleFavorite(entry.path.clone()),
                        ));
                        let is_doc_ext = matches!(
                            entry.kind,
                            crate::app::messages::LibraryItemKind::Pdf
                                | crate::app::messages::LibraryItemKind::Cbz
                        );
                        if is_doc_ext && self.is_path_under_novel_roots(&entry.path) {
                            if crate::app::dark_mode_jobs::has_valid_dark_mode_backup(&entry.path) {
                                items = items.push(menu_item(
                                    "Restore Light Mode".into(),
                                    false,
                                    Message::RestoreNovelLightMode(entry.path.clone()),
                                ));
                            } else {
                                items = items.push(menu_item(
                                    "Make Dark Mode".into(),
                                    false,
                                    Message::StartNovelDarkModeConvert(entry.path.clone()),
                                ));
                            }
                        }
                        items = items
                            .push(menu_item(
                                "Open in File Manager".into(),
                                false,
                                Message::ContextOpenInFileManager(entry.path.clone()),
                            ))
                            .push(menu_item(
                                "Hide Chapter".into(),
                                false,
                                Message::ContextHidePaths(vec![entry.path.clone()]),
                            ))
                            .push(menu_item(
                                "Delete Chapter".into(),
                                true,
                                Message::ContextDeleteChapters(vec![entry.path.clone()]),
                            ));
                    }
                } else {
                    items = items.push(menu_item("Close".into(), false, Message::CloseContextMenu));
                }
            }
        }

        let card = iced::widget::opaque(
            container(items)
                .width(Length::Fixed(menu_w))
                .padding(5)
                .style(move |_| container::Style {
                    background: Some(Background::Color(if p.is_light {
                        Color::WHITE
                    } else {
                        Color::from_rgb8(30, 30, 34)
                    })),
                    border: Border {
                        color: if p.is_light {
                            Color::from_rgb8(210, 210, 216)
                        } else {
                            Color::from_rgb8(46, 46, 52)
                        },
                        width: 1.0,
                        radius: 10.0.into(),
                    },
                    shadow: Shadow {
                        color: Color::from_rgba(0.0, 0.0, 0.0, 0.62),
                        offset: Vector::new(0.0, 12.0),
                        blur_radius: 30.0,
                    },
                    ..Default::default()
                }),
        );

        let px = menu.pos.0.clamp(8.0, (self.window_width - menu_w - 12.0).max(8.0));
        let py = menu.pos.1.clamp(8.0, (self.window_height - 260.0).max(8.0));

        let dismiss = iced::widget::mouse_area(
            container(row![])
                .width(Length::Fill)
                .height(Length::Fill),
        )
        .on_press(Message::CloseContextMenu)
        .on_right_press(Message::CloseContextMenu);

        let positioned = column![
            vertical_space().height(Length::Fixed(py)),
            row![horizontal_space().width(Length::Fixed(px)), card, horizontal_space()],
            vertical_space(),
        ]
        .width(Length::Fill)
        .height(Length::Fill);

        Stack::new()
            .push(dismiss)
            .push(positioned)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }

    fn view_compatibility_modal(&self, p: UiPalette) -> Element<'_, Message> {
        let d = &self.diagnostics;
        let mut tool_rows = Column::new().spacing(6);

        for tool in d.tools.iter().chain(d.fonts_and_data.iter()) {
            let status_text = if tool.available { "[OK]" } else { "[MISSING]" };
            let status_color = if tool.available {
                Color::from_rgb8(74, 222, 128)
            } else {
                Color::from_rgb8(248, 113, 113)
            };

            let mut item = column![
                row![
                    u_text(status_text).size(12).color(status_color),
                    u_text(&tool.name).size(13).color(p.text_primary),
                    horizontal_space(),
                ]
                .spacing(8),
                u_text(&tool.version_or_note).size(11).color(p.text_muted),
            ]
            .spacing(2);

            if !tool.available {
                item = item.push(
                    u_text(format!("Install: {}", tool.arch_install_hint))
                        .size(11)
                        .color(Color::from_rgb8(251, 191, 36)),
                );
            }

            tool_rows = tool_rows.push(
                container(item)
                    .padding(8)
                    .width(Length::Fill)
                    .style(card_style(p)),
            );
        }

        let modal_card = container(
            column![
                row![
                    self.txt_bold("System Diagnostics")
                        .size(20)
                        .color(p.text_primary),
                    horizontal_space(),
                    button(icon(IconKind::Close, 16.0))
                        .padding([6, 8])
                        .style(icon_button_style(p))
                        .on_press(Message::ToggleDiagnosticsModal),
                ]
                .align_y(Alignment::Center),
                self.txt(d.summary_badge()).size(12).color(p.text_muted),
                scrollable(tool_rows).height(Length::Fixed(340.0)),
            ]
            .spacing(12),
        )
        .width(Length::Fixed((self.window_width - 48.0).clamp(360.0, 560.0)))
        .padding(20)
        .style(move |_| container::Style {
            background: Some(Background::Color(if p.is_light {
                Color::WHITE
            } else {
                Color::from_rgb8(24, 24, 27)
            })),
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: 18.0.into(),
            },
            shadow: Shadow {
                color: Color::from_rgba(0.0, 0.0, 0.0, 0.65),
                offset: Vector::new(0.0, 18.0),
                blur_radius: 42.0,
            },
            ..Default::default()
        });

        let backdrop = iced::widget::opaque(
            iced::widget::mouse_area(
                container(row![])
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .style(|_| container::Style {
                        background: Some(Background::Color(Color::from_rgba(0.0, 0.0, 0.0, 0.72))),
                        ..Default::default()
                    }),
            )
            .on_press(Message::ToggleDiagnosticsModal)
            .on_right_press(Message::ToggleDiagnosticsModal),
        );

        let centered_card = container(iced::widget::opaque(modal_card))
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill);

        Stack::new()
            .push(backdrop)
            .push(centered_card)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }

    fn view_wayland_drop_overlay(&self, p: UiPalette) -> Element<'_, Message> {
        let count = self.hovered_drop_files.len().max(1);
        container(
            container(
                column![
                    icon(IconKind::OpenFile, 44.0),
                    self.txt_bold("Drop Files to Open")
                        .size(26)
                        .color(p.text_primary),
                    self.txt(format!("Release to open {} item(s)", count))
                        .size(15)
                        .color(p.text_muted),
                ]
                .spacing(14)
                .align_x(Alignment::Center),
            )
            .padding([52, 68])
            .style(drop_zone_overlay_style(p)),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .style(|_| container::Style {
            background: Some(Background::Color(Color::from_rgba(0.0, 0.0, 0.0, 0.88))),
            ..Default::default()
        })
        .into()
    }
}
