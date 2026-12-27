mod library;
mod panels;
mod sidebar;

use crate::app::messages::{ActiveContentType, Message};
use crate::app::AetherApp;
use crate::icons::{icon, IconKind};
use crate::theme::{
    accent_button_style, canvas_backdrop_style, card_style, drop_zone_overlay_style,
    floating_hud_pill_style, icon_button_style, icon_toggle_style, pill_button_style,
    sidebar_style, tab_button_style, top_bar_style, UiPalette, ACCENT_SWATCHES, HEADER_HEIGHT,
};
use crate::widgets::color_picker::ColorPicker;
use crate::widgets::doc_viewport::DocumentViewport;
use crate::widgets::image_viewport::InteractiveViewport;
use crate::widgets::slide_overlay::SlideOverlay;
use aether_core::{AppMode, ReadingDirection, UiThemePreset, ZoomMode};
use iced::widget::text::{IntoFragment, Shaping, Wrapping};
use iced::widget::{
    button, column, container, horizontal_space, image as iced_image, row, scrollable, slider,
    text, text_input, tooltip, vertical_space, Column, Row, Stack,
};
use iced::{Alignment, Background, Border, Color, ContentFit, Element, Length, Shadow, Vector};

/// Unicode / Arabic-safe text helper using `Shaping::Advanced` (HarfBuzz + BiDi + font fallback).
pub fn u_text<'a>(content: impl IntoFragment<'a>) -> iced::widget::Text<'a> {
    text(content).shaping(Shaping::Advanced)
}

/// Sleek dark hover tooltip explaining any button, filter, or export format.
pub fn tip<'a>(
    content: impl Into<Element<'a, Message>>,
    label: impl IntoFragment<'a>,
    position: tooltip::Position,
) -> Element<'a, Message> {
    tooltip(
        content,
        container(
            u_text(label)
                .size(11)
                .color(Color::from_rgb8(232, 238, 248)),
        )
        .padding([5, 9])
        .style(|_| container::Style {
            background: Some(Background::Color(Color::from_rgba8(18, 20, 28, 0.96))),
            border: Border {
                color: Color::from_rgba(1.0, 1.0, 1.0, 0.14),
                width: 1.0,
                radius: 6.0.into(),
            },
            shadow: Shadow {
                color: Color::from_rgba(0.0, 0.0, 0.0, 0.50),
                offset: Vector::new(0.0, 3.0),
                blur_radius: 10.0,
            },
            ..Default::default()
        }),
        position,
    )
    .gap(6)
    .into()
}

impl AetherApp {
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

            let top_offset = -(HEADER_HEIGHT + 8.0) * (1.0 - top_eased);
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

            let mut stack = Stack::new()
                .push(container(main_row).width(Length::Fill).height(Length::Fill));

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
            // Library & Empty Start Screen: keep header bar docked cleanly at top.
            let mut root = Column::new()
                .width(Length::Fill)
                .height(Length::Fill)
                .push(self.view_header_bar(p));

            if let Some(err) = &self.error_banner {
                root = root.push(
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
                );
            }

            root.push(self.view_active_canvas()).into()
        };

        if self.show_settings_modal {
            Stack::new()
                .push(base_layout)
                .push(self.view_settings_modal(p))
                .width(Length::Fill)
                .height(Length::Fill)
                .into()
        } else if self.show_diagnostics_modal {
            Stack::new()
                .push(base_layout)
                .push(self.view_compatibility_modal(p))
                .width(Length::Fill)
                .height(Length::Fill)
                .into()
        } else {
            base_layout
        }
    }

    fn view_header_bar(&self, p: UiPalette) -> Element<'_, Message> {
        let mut left_group = row![
            tip(
                button(icon(IconKind::OpenFile, 16.0))
                    .padding([6, 8])
                    .style(icon_button_style(p))
                    .on_press(Message::RequestOpenFiles),
                "Open File (Ctrl+O)",
                tooltip::Position::Bottom,
            ),
            tip(
                button(icon(IconKind::OpenFolder, 16.0))
                    .padding([6, 8])
                    .style(icon_button_style(p))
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
                    .style(icon_button_style(p))
                    .on_press(Message::GoHome),
                "Home — Tracked Series",
                tooltip::Position::Bottom,
            ));
        }

        if !self.library_items.is_empty() && self.content_type != ActiveContentType::Library {
            left_group = left_group.push(tip(
                button(icon(IconKind::Library, 16.0))
                    .padding([6, 8])
                    .style(icon_button_style(p))
                    .on_press(Message::ReturnToLibrary),
                "Back to Folder Library",
                tooltip::Position::Bottom,
            ));
        }

        if self.content_type == ActiveContentType::Library && self.last_reading_session.is_some() {
            left_group = left_group.push(tip(
                button(
                    row![
                        icon(IconKind::ArrowLeft, 14.0),
                        u_text("Back").size(11),
                    ]
                    .spacing(5)
                    .align_y(Alignment::Center),
                )
                .padding([5, 10])
                .style(accent_button_style(p))
                .on_press(Message::ResumeReading),
                "Return to where you left off (Esc)",
                tooltip::Position::Bottom,
            ));
        }

        if self.library_root.is_some() {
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
                .style(icon_toggle_style(p, is_tracked))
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
                .style(icon_toggle_style(p, self.is_fullscreen))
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
                                u_text(self.doc_layout_mode.label()).size(11),
                            ]
                            .spacing(5)
                            .align_y(Alignment::Center),
                        )
                        .padding([5, 8])
                        .style(pill_button_style(p))
                        .on_press(Message::CycleDocLayoutMode),
                        "Cycle Layout: Scroll / Single / Spread (D)",
                        tooltip::Position::Bottom,
                    ));

                    if self.content_type == ActiveContentType::Cbz {
                        let dir_label = match self.cbz_direction {
                            ReadingDirection::RightToLeft => "RTL",
                            ReadingDirection::LeftToRight => "LTR",
                        };
                        right_group = right_group.push(tip(
                            button(u_text(dir_label).size(11))
                                .padding([5, 8])
                                .style(pill_button_style(p))
                                .on_press(Message::ToggleReadingDirection),
                            "Reading Direction: RTL Manga / LTR Western (R)",
                            tooltip::Position::Bottom,
                        ));
                    }

                    if self.content_type == ActiveContentType::Pdf {
                        right_group = right_group
                            .push(tip(
                                button(icon(IconKind::Search, 16.0))
                                    .padding([6, 8])
                                    .style(icon_button_style(p))
                                    .on_press(Message::OpenSearch),
                                "Search Inside PDF (Ctrl+F)",
                                tooltip::Position::Bottom,
                            ))
                            .push(tip(
                                button(icon(IconKind::RotateCw, 16.0))
                                    .padding([6, 8])
                                    .style(icon_button_style(p))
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
                                .style(icon_button_style(p))
                                .on_press(Message::DocRotateCw),
                            "Rotate 90° CW (Ctrl+R)",
                            tooltip::Position::Bottom,
                        ))
                        .push(tip(
                            button(icon(IconKind::Crop, 16.0))
                                .padding([6, 8])
                                .style(icon_toggle_style(p, is_edit))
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
                        .style(icon_toggle_style(p, is_ocr))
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
                        .style(icon_toggle_style(
                            p,
                            self.config.show_info_panel
                                && !matches!(self.mode, AppMode::ImageEditor | AppMode::OcrInspector),
                        ))
                        .on_press(Message::ToggleInfoPanel),
                    "Properties & GPU Telemetry (I)",
                    tooltip::Position::Bottom,
                ))
                .push(tip(
                    button(icon(IconKind::SidebarMenu, 16.0))
                        .padding([6, 8])
                        .style(icon_toggle_style(p, self.config.show_sidebar))
                        .on_press(Message::ToggleSidebar),
                    "Toggle Sidebar (Tab / B)",
                    tooltip::Position::Bottom,
                ));
        }

        // Settings gear icon always accessible from top bar (also via Ctrl+Alt+S).
        right_group = right_group.push(tip(
            button(icon(IconKind::Settings, 16.0))
                .padding([6, 8])
                .style(icon_toggle_style(p, self.show_settings_modal))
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
                .color(p.text_primary),
        )
        .width(Length::Fill)
        .height(Length::Fixed(HEADER_HEIGHT))
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .padding([0, 230]);

        container(Stack::new().push(title_overlay).push(controls_row))
            .width(Length::Fill)
            .height(Length::Fixed(HEADER_HEIGHT))
            .style(top_bar_style(p))
            .into()
    }

    fn view_bottom_hud(&self, p: UiPalette) -> Element<'_, Message> {
        let total_items = match self.content_type {
            ActiveContentType::Pdf | ActiveContentType::Cbz => self.current_doc_page_count(),
            ActiveContentType::Image => self.directory_files.len(),
            _ => 0,
        };

        let center_counter: Element<'_, Message> = if self.page_jump_editing {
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
                        .on_press(Message::PrevItem),
                    "Previous (←)",
                    tooltip::Position::Top,
                ),
                center_counter,
                tip(
                    button(icon(IconKind::ChevronRight, 15.0))
                        .padding([6, 9])
                        .style(icon_button_style(p))
                        .on_press(Message::NextItem),
                    "Next (→)",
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
                    .style(icon_toggle_style(p, self.doc_page_gap == 0.0))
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
                    prev_chapter_label: self.prev_chapter_entry().map(|e| e.title.as_str()),
                    next_chapter_label: self.next_chapter_entry().map(|e| e.title.as_str()),
                    current_chapter_label: self.current_chapter_entry().map(|e| e.title.as_str()),
                    has_library: self.library_items.len() > 1,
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
            ActiveContentType::None => self.view_empty_state(p),
        }
    }

    fn view_empty_state(&self, p: UiPalette) -> Element<'_, Message> {
        let tracked_folders = self.tracker.tracked_folders_sorted();
        let now_secs = aether_core::tracking::current_unix_secs();

        let hero = column![
            u_text("AetherView").size(30).color(p.text_primary),
            u_text("Drop images, PDFs, CBZ archives, or a manga folder anywhere")
                .size(13)
                .color(p.text_muted),
            row![
                button(
                    row![icon(IconKind::OpenFile, 16.0), u_text("Open File").size(13)]
                        .spacing(8)
                        .align_y(Alignment::Center),
                )
                .padding([9, 18])
                .style(accent_button_style(p))
                .on_press(Message::RequestOpenFiles),
                button(
                    row![
                        icon(IconKind::OpenFolder, 16.0),
                        u_text("Open Folder / Library").size(13)
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                )
                .padding([9, 18])
                .style(pill_button_style(p))
                .on_press(Message::RequestOpenDirectory),
            ]
            .spacing(12),
            u_text("Double-Click / F Fullscreen  ·  Ctrl+Alt+S Settings  ·  E Edit  ·  Ctrl+F Search  ·  [ / ] Chapters")
                .size(11)
                .color(p.text_muted),
        ]
        .spacing(14)
        .align_x(Alignment::Center);

        if tracked_folders.is_empty() {
            return container(hero)
                .width(Length::Fill)
                .height(Length::Fill)
                .center_x(Length::Fill)
                .center_y(Length::Fill)
                .style(canvas_backdrop_style(p))
                .into();
        }

        // Responsive Tracked Series Shelf right on the Home screen!
        let avail_w = (self.window_width - 72.0).max(340.0);
        let card_w: f32 = 340.0;
        let spacing: f32 = 16.0;
        let cols = ((avail_w + spacing) / (card_w + spacing))
            .floor()
            .max(1.0) as usize;

        let mut grid = Column::new().spacing(spacing);
        for chunk in tracked_folders.chunks(cols) {
            let mut r = Row::new().spacing(spacing);
            for folder in chunk {
                let path = std::path::PathBuf::from(&folder.folder_path);
                let completed = folder.chapters.values().filter(|c| c.completed).count();
                let total_ch = folder.cached_total_chapters.max(folder.chapters.len());
                let ratio = if total_ch > 0 {
                    (completed as f32 / total_ch as f32).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let pct = (ratio * 100.0).round() as u32;
                let when = aether_core::tracking::format_relative_timestamp(folder.updated_at, now_secs);

                let cover_view: Element<'_, Message> =
                    if let Some((_, _, handle)) = self.home_series_covers.get(&folder.folder_path) {
                        iced_image(handle.clone())
                            .width(Length::Fixed(88.0))
                            .height(Length::Fixed(126.0))
                            .content_fit(ContentFit::Cover)
                            .into()
                    } else {
                        container(icon(IconKind::Library, 22.0))
                            .width(Length::Fixed(88.0))
                            .height(Length::Fixed(126.0))
                            .center_x(Length::Fill)
                            .center_y(Length::Fill)
                            .style(move |_| container::Style {
                                background: Some(Background::Color(p.bg_canvas)),
                                border: Border {
                                    color: p.border,
                                    width: 1.0,
                                    radius: 6.0.into(),
                                },
                                ..Default::default()
                            })
                            .into()
                    };

                let last_ch_label = folder
                    .last_chapter_title
                    .clone()
                    .or_else(|| folder.last_chapter_key.clone())
                    .unwrap_or_else(|| "Not started yet".into());
                let page_label = if folder.last_total_pages > 0 {
                    format!(
                        "{}  ·  P.{} / {}",
                        Self::truncate_title(&last_ch_label, 20),
                        folder.last_page + 1,
                        folder.last_total_pages
                    )
                } else if folder.last_chapter_key.is_some() {
                    format!(
                        "{}  ·  P.{}",
                        Self::truncate_title(&last_ch_label, 22),
                        folder.last_page + 1
                    )
                } else {
                    last_ch_label
                };

                let fill_p = (ratio * 1000.0).round() as u16;
                let rest_p = 1000u16.saturating_sub(fill_p);
                let progress_bar = container(
                    row![
                        container(horizontal_space())
                            .width(Length::FillPortion(fill_p.max(if ratio > 0.0 { 1 } else { 0 })))
                            .height(Length::Fixed(4.0))
                            .style(move |_| container::Style {
                                background: Some(Background::Color(p.accent)),
                                border: Border {
                                    radius: 2.0.into(),
                                    ..Default::default()
                                },
                                ..Default::default()
                            }),
                        container(horizontal_space())
                            .width(Length::FillPortion(rest_p.max(1)))
                            .height(Length::Fixed(4.0)),
                    ]
                    .width(Length::Fill)
                    .height(Length::Fixed(4.0)),
                )
                .width(Length::Fill)
                .height(Length::Fixed(4.0))
                .style(move |_| container::Style {
                    background: Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.10))),
                    border: Border {
                        radius: 2.0.into(),
                        ..Default::default()
                    },
                    ..Default::default()
                });

                let mut meta_badges = row![
                    u_text(format!("{}/{} read ({}%)", completed, total_ch, pct))
                        .size(10)
                        .color(p.text_muted),
                ]
                .spacing(6)
                .align_y(Alignment::Center);

                if let Some(z) = folder.saved_zoom {
                    if (z - 1.0).abs() > 0.02 {
                        meta_badges = meta_badges.push(
                            container(
                                u_text(format!("{:.0}%", z * 100.0))
                                    .size(9)
                                    .color(p.accent),
                            )
                            .padding([1, 5])
                            .style(move |_| container::Style {
                                background: Some(Background::Color(p.accent_soft)),
                                border: Border {
                                    color: p.accent_border,
                                    width: 1.0,
                                    radius: 4.0.into(),
                                },
                                ..Default::default()
                            }),
                        );
                    }
                }
                if !when.is_empty() {
                    meta_badges = meta_badges
                        .push(horizontal_space())
                        .push(u_text(when).size(10).color(p.text_muted));
                }

                let details = column![
                    row![
                        u_text(Self::truncate_title(&folder.display_name, 22))
                            .size(14)
                            .color(p.text_primary)
                            .wrapping(Wrapping::None),
                        horizontal_space(),
                        tip(
                            button(icon(IconKind::StarFilled, 13.0))
                                .padding([3, 5])
                                .style(icon_button_style(p))
                                .on_press(Message::UntrackFolderPath(path.clone())),
                            "Remove from Tracked Series",
                            tooltip::Position::Top,
                        ),
                    ]
                    .align_y(Alignment::Center),
                    u_text(page_label)
                        .size(11)
                        .color(p.text_muted)
                        .wrapping(Wrapping::None),
                    progress_bar,
                    meta_badges,
                    vertical_space(),
                    row![
                        button(
                            row![icon(IconKind::Play, 11.0), u_text("Continue").size(11)]
                                .spacing(5)
                                .align_y(Alignment::Center),
                        )
                        .padding([5, 11])
                        .style(accent_button_style(p))
                        .on_press(Message::OpenTrackedSeries {
                            folder_path: path.clone(),
                            resume_directly: true,
                        }),
                        button(
                            row![icon(IconKind::Library, 11.0), u_text("Grid").size(11)]
                                .spacing(5)
                                .align_y(Alignment::Center),
                        )
                        .padding([5, 10])
                        .style(pill_button_style(p))
                        .on_press(Message::OpenTrackedSeries {
                            folder_path: path,
                            resume_directly: false,
                        }),
                    ]
                    .spacing(6),
                ]
                .spacing(6)
                .width(Length::Fill)
                .height(Length::Fixed(126.0));

                let card = container(
                    row![cover_view, details]
                        .spacing(12)
                        .align_y(Alignment::Center),
                )
                .width(Length::Fixed(card_w))
                .padding(10)
                .style(card_style(p));

                r = r.push(card);
            }
            grid = grid.push(r);
        }

        let shelf = column![
            row![
                icon(IconKind::StarFilled, 16.0),
                u_text("Tracked Series").size(16).color(p.text_primary),
                u_text(format!("({})", tracked_folders.len()))
                    .size(12)
                    .color(p.text_muted),
                horizontal_space(),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            grid,
        ]
        .spacing(14)
        .width(Length::Fill);

        container(
            scrollable(
                column![hero, shelf]
                    .spacing(34)
                    .align_x(Alignment::Center)
                    .padding([36, 36])
                    .width(Length::Fill),
            )
            .width(Length::Fill)
            .height(Length::Fill),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .style(canvas_backdrop_style(p))
        .into()
    }

    /// Sleek Theme & Custom Accent Color Picker Modal opened with `Ctrl+Alt+S`.
    fn view_settings_modal(&self, p: UiPalette) -> Element<'_, Message> {
        let [r, g, b] = self.config.accent_rgb;
        let hex_label = format!("#{:02X}{:02X}{:02X}", r, g, b);

        let theme_row = UiThemePreset::ALL
            .into_iter()
            .fold(row![].spacing(6), |row_acc, preset| {
                row_acc.push(
                    button(u_text(preset.label()).size(11))
                        .width(Length::Fill)
                        .padding([6, 4])
                        .style(tab_button_style(p, self.config.ui_theme == preset))
                        .on_press(Message::SetUiTheme(preset)),
                )
            });

        let swatch_row = ACCENT_SWATCHES
            .into_iter()
            .fold(row![].spacing(6), |row_acc, (name, rgb)| {
                let is_cur = self.config.accent_rgb == rgb;
                let col = Color::from_rgb8(rgb[0], rgb[1], rgb[2]);
                row_acc.push(tip(
                    button(container(row![]).width(Length::Fixed(24.0)).height(Length::Fixed(24.0)))
                        .padding(0)
                        .style(move |_theme, _status| button::Style {
                            background: Some(Background::Color(col)),
                            border: Border {
                                color: if is_cur {
                                    p.text_primary
                                } else {
                                    Color::from_rgba(1.0, 1.0, 1.0, 0.22)
                                },
                                width: if is_cur { 2.5 } else { 1.0 },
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
            .width(Length::Fixed(34.0))
            .height(Length::Fixed(22.0))
            .style(move |_| container::Style {
                background: Some(Background::Color(p.accent)),
                border: Border {
                    color: p.border,
                    width: 1.0,
                    radius: 5.0.into(),
                },
                ..Default::default()
            });

        let picker = ColorPicker {
            hue: self.accent_hsv.0,
            sat: self.accent_hsv.1,
            val: self.accent_hsv.2,
        };

        let modal_card = container(
            column![
                row![
                    u_text("Appearance & Settings (Ctrl+Alt+S)")
                        .size(15)
                        .color(p.text_primary),
                    horizontal_space(),
                    button(icon(IconKind::Close, 14.0))
                        .padding([5, 8])
                        .style(icon_button_style(p))
                        .on_press(Message::ToggleSettingsModal),
                ]
                .align_y(Alignment::Center),
                container(
                    column![
                        u_text("Theme Preset").size(12).color(p.text_muted),
                        theme_row,
                    ]
                    .spacing(8),
                )
                .padding(10)
                .width(Length::Fill)
                .style(card_style(p)),
                container(
                    column![
                        row![
                            u_text("Accent Color").size(12).color(p.text_muted),
                            horizontal_space(),
                            preview_swatch,
                            u_text(hex_label).size(12).color(p.text_primary),
                        ]
                        .spacing(8)
                        .align_y(Alignment::Center),
                        Element::from(picker),
                        swatch_row,
                        row![
                            u_text(format!("R {}", r)).size(10).color(p.text_muted).width(Length::Fixed(38.0)),
                            slider(0..=255, r, Message::SetAccentR).width(Length::Fill),
                        ]
                        .spacing(6)
                        .align_y(Alignment::Center),
                        row![
                            u_text(format!("G {}", g)).size(10).color(p.text_muted).width(Length::Fixed(38.0)),
                            slider(0..=255, g, Message::SetAccentG).width(Length::Fill),
                        ]
                        .spacing(6)
                        .align_y(Alignment::Center),
                        row![
                            u_text(format!("B {}", b)).size(10).color(p.text_muted).width(Length::Fixed(38.0)),
                            slider(0..=255, b, Message::SetAccentB).width(Length::Fill),
                        ]
                        .spacing(6)
                        .align_y(Alignment::Center),
                    ]
                    .spacing(8),
                )
                .padding(10)
                .width(Length::Fill)
                .style(card_style(p)),
                row![
                    button(u_text("Reset Defaults").size(12))
                        .padding([6, 12])
                        .style(pill_button_style(p))
                        .on_press(Message::ResetAppearance),
                    horizontal_space(),
                    button(u_text("Done").size(12))
                        .padding([6, 18])
                        .style(accent_button_style(p))
                        .on_press(Message::ToggleSettingsModal),
                ]
                .align_y(Alignment::Center),
            ]
            .spacing(12),
        )
        .width(Length::Fixed(430.0))
        .padding(16)
        .style(sidebar_style(p));

        container(modal_card)
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill)
            .style(|_| container::Style {
                background: Some(Background::Color(Color::from_rgba(0.0, 0.0, 0.0, 0.68))),
                ..Default::default()
            })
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
                    u_text("System Diagnostics (F12)")
                        .size(15)
                        .color(p.text_primary),
                    horizontal_space(),
                    button(icon(IconKind::Close, 14.0))
                        .padding([5, 8])
                        .style(accent_button_style(p))
                        .on_press(Message::ToggleDiagnosticsModal),
                ]
                .align_y(Alignment::Center),
                u_text(d.summary_badge()).size(11).color(p.text_muted),
                scrollable(tool_rows).height(Length::Fixed(330.0)),
            ]
            .spacing(10),
        )
        .width(Length::Fixed(560.0))
        .padding(16)
        .style(sidebar_style(p));

        container(modal_card)
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill)
            .style(|_| container::Style {
                background: Some(Background::Color(Color::from_rgba(0.0, 0.0, 0.0, 0.72))),
                ..Default::default()
            })
            .into()
    }

    fn view_wayland_drop_overlay(&self, p: UiPalette) -> Element<'_, Message> {
        let count = self.hovered_drop_files.len().max(1);
        container(
            container(
                column![
                    u_text("Drop Files to Open").size(22).color(p.text_primary),
                    u_text(format!("Release to open {} item(s)", count))
                        .size(13)
                        .color(p.text_muted),
                ]
                .spacing(10)
                .align_x(Alignment::Center),
            )
            .padding(40)
            .style(drop_zone_overlay_style(p)),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .style(canvas_backdrop_style(p))
        .into()
    }
}
