use crate::app::messages::{EditorTab, Message};
use crate::app::AetherApp;
use crate::icons::{icon, IconKind};
use crate::theme::{
    accent_button_style, active_card_style, card_style, card_toggle_style, pill_button_style,
    pill_toggle_style, sidebar_style, tab_button_style, UiPalette, HEADER_HEIGHT,
    RIGHT_PANEL_WIDTH,
};
use crate::ui::{tip, u_text};
use crate::widgets::scrub_number::ScrubNumber;
use aether_core::AppMode;
use aether_editing::{AspectRatioPreset, EditOperation, ExportFormatChoice, ResampleFilter};
use iced::widget::text::Wrapping;
use iced::widget::{
    button, checkbox, column, container, horizontal_space, row, scrollable, slider, tooltip,
    Column,
};
use iced::{Alignment, Color, Element, Length, Padding};

fn filter_tooltip(flt: ResampleFilter) -> &'static str {
    match flt {
        ResampleFilter::Lanczos3 => "Sharpest detail — best for photos & downscaling",
        ResampleFilter::CatmullRom => "Smooth balanced interpolation for general resizing",
        ResampleFilter::Triangle => "Fast soft bilinear scaling",
        ResampleFilter::Nearest => "Crisp hard pixels — best for pixel art & UI screenshots",
    }
}

fn format_tooltip(fmt: ExportFormatChoice) -> &'static str {
    match fmt {
        ExportFormatChoice::Png => "Lossless compression with full transparency",
        ExportFormatChoice::Jpeg => "Small file size with adjustable lossy quality",
        ExportFormatChoice::WebP => "Modern compact lossless web format",
        ExportFormatChoice::Tiff => "High-precision archival format",
        ExportFormatChoice::Qoi => "Ultra-fast lossless image format",
    }
}

impl AetherApp {
    pub fn view_right_contextual_panel(&self) -> Option<Element<'_, Message>> {
        if !self.is_viewer_overlay_mode() {
            return None;
        }
        let p = self.palette;

        let panel_content: Element<'_, Message> = match self.mode {
            AppMode::ImageEditor => self.view_editor_panel(p),
            AppMode::OcrInspector => self.view_ocr_panel(p),
            _ => {
                if !self.config.show_info_panel {
                    return None;
                }
                self.view_metadata_panel(p)
            }
        };

        Some(
            row![
                container(horizontal_space())
                    .width(Length::Fixed(1.0))
                    .height(Length::Fill)
                    .style(crate::theme::hairline_style(p)),
                container(panel_content)
                    .width(Length::Fixed(RIGHT_PANEL_WIDTH - 1.0))
                    .height(Length::Fill)
                    .style(sidebar_style(p))
                    .padding(Padding {
                        top: HEADER_HEIGHT + 10.0,
                        right: 10.0,
                        bottom: 10.0,
                        left: 10.0,
                    }),
            ]
            .width(Length::Fixed(RIGHT_PANEL_WIDTH))
            .height(Length::Fill)
            .into(),
        )
    }

    fn view_metadata_panel(&self, p: UiPalette) -> Element<'_, Message> {
        let mut col = Column::new().spacing(10);
        col = col.push(u_text("Properties").size(14).color(p.text_primary));

        if let Some(frame) = &self.active_frame {
            let m = &frame.metadata;
            let mut info_col = column![
                u_text(format!("File: {}", m.file_name))
                    .size(11)
                    .color(p.text_primary)
                    .wrapping(Wrapping::WordOrGlyph),
                u_text(format!("Resolution: {} × {} px", frame.width, frame.height))
                    .size(11)
                    .color(p.text_muted),
                u_text(format!("Format: {}", m.format_name))
                    .size(11)
                    .color(p.text_muted),
                u_text(format!("Size: {:.1} KB", m.file_size_bytes as f64 / 1024.0))
                    .size(11)
                    .color(p.text_muted),
                u_text(format!("Color Space: {}", m.color_space))
                    .size(11)
                    .color(p.text_muted),
            ]
            .spacing(4);

            if let Some(cam) = &m.exif.camera_model {
                info_col = info_col.push(u_text(format!("Camera: {}", cam)).size(11).color(p.text_muted));
            }
            if let Some(iso) = m.exif.iso {
                info_col = info_col.push(u_text(format!("ISO: {}", iso)).size(11).color(p.text_muted));
            }
            if let Some(exp) = &m.exif.exposure_time {
                info_col = info_col.push(u_text(format!("Shutter: {}", exp)).size(11).color(p.text_muted));
            }
            if let Some(fnum) = &m.exif.f_number {
                info_col = info_col.push(u_text(format!("Aperture: {}", fnum)).size(11).color(p.text_muted));
            }

            col = col.push(
                container(info_col)
                    .padding(10)
                    .width(Length::Fill)
                    .style(card_style(p)),
            );
        }

        if let Some(pdf) = &self.pdf_doc {
            col = col.push(
                container(
                    column![
                        u_text("PDF Engine").size(12).color(p.text_primary),
                        u_text(&pdf.active_engine_name)
                            .size(11)
                            .color(Color::from_rgb8(74, 222, 128)),
                        u_text(format!("Pages: {}", pdf.page_count()))
                            .size(11)
                            .color(p.text_muted),
                        u_text(format!(
                            "GPU Page Surfaces: {} / 28 max",
                            self.doc_page_textures.len()
                        ))
                        .size(11)
                        .color(p.text_muted),
                        u_text(format!(
                            "Sidebar Thumbs: {} / 128 LRU",
                            self.doc_thumbs.len()
                        ))
                        .size(11)
                        .color(p.text_muted),
                    ]
                    .spacing(4),
                )
                .padding(10)
                .width(Length::Fill)
                .style(card_style(p)),
            );
        }

        col = col.push(
            container(
                column![
                    u_text("GPU Telemetry (F12: Report)").size(12).color(p.text_primary),
                    u_text(format!(
                        "Cached Surfaces: {}",
                        self.gpu_manager.cached_texture_count()
                    ))
                    .size(11)
                    .color(p.text_muted),
                    u_text(format!(
                        "VRAM Budget: {:.1} / {} MB",
                        self.gpu_manager.vram_usage_mb(),
                        self.config.vram_limit_mb.min(1024)
                    ))
                    .size(11)
                    .color(p.text_muted),
                ]
                .spacing(4),
            )
            .padding(10)
            .width(Length::Fill)
            .style(card_style(p)),
        );

        scrollable(col).height(Length::Fill).into()
    }

    fn view_editor_panel(&self, p: UiPalette) -> Element<'_, Message> {
        let can_undo = self.edit_pipeline.can_undo();
        let can_redo = self.edit_pipeline.can_redo();
        let modified = self.edit_pipeline.is_modified() || self.pending_crop_rect().is_some();

        let top_actions = row![
            tip(
                button(icon(IconKind::Undo, 14.0))
                    .padding([5, 8])
                    .style(pill_button_style(p))
                    .on_press_maybe(can_undo.then_some(Message::UndoEdit)),
                "Undo Last Edit (Ctrl+Z)",
                tooltip::Position::Bottom,
            ),
            tip(
                button(icon(IconKind::Redo, 14.0))
                    .padding([5, 8])
                    .style(pill_button_style(p))
                    .on_press_maybe(can_redo.then_some(Message::RedoEdit)),
                "Redo Edit (Ctrl+Y)",
                tooltip::Position::Bottom,
            ),
            tip(
                button(
                    row![icon(IconKind::Reset, 13.0), u_text("Reset").size(11)]
                        .spacing(4)
                        .align_y(Alignment::Center),
                )
                .padding([5, 8])
                .style(pill_button_style(p))
                .on_press_maybe(modified.then_some(Message::ResetEdits)),
                "Reset All Edits & Crop",
                tooltip::Position::Bottom,
            ),
            horizontal_space(),
            tip(
                button(
                    row![icon(IconKind::Compare, 13.0), u_text("Orig").size(11)]
                        .spacing(4)
                        .align_y(Alignment::Center),
                )
                .padding([5, 8])
                .style(tab_button_style(p, self.compare_original))
                .on_press(Message::ToggleCompareOriginal(!self.compare_original)),
                "Toggle Original Unedited Image",
                tooltip::Position::Bottom,
            ),
        ]
        .spacing(4)
        .align_y(Alignment::Center);

        let tabs = row![
            button(
                row![icon(IconKind::Crop, 13.0), u_text("Crop").size(11)]
                    .spacing(4)
                    .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .padding([6, 4])
            .style(tab_button_style(
                p,
                self.editor_tab == EditorTab::CropAndTransform
            ))
            .on_press(Message::SetEditorTab(EditorTab::CropAndTransform)),
            button(
                row![icon(IconKind::Adjust, 13.0), u_text("Adjust").size(11)]
                    .spacing(4)
                    .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .padding([6, 4])
            .style(tab_button_style(p, self.editor_tab == EditorTab::Adjust))
            .on_press(Message::SetEditorTab(EditorTab::Adjust)),
            button(
                row![icon(IconKind::Save, 13.0), u_text("Export").size(11)]
                    .spacing(4)
                    .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .padding([6, 4])
            .style(tab_button_style(
                p,
                self.editor_tab == EditorTab::ResizeAndExport
            ))
            .on_press(Message::SetEditorTab(EditorTab::ResizeAndExport)),
        ]
        .spacing(4);

        let mut col = Column::new()
            .spacing(10)
            .push(u_text("Image Editor").size(14).color(p.text_primary))
            .push(top_actions)
            .push(tabs);

        if let Some((_, _, pw, ph)) = self.pending_crop_rect() {
            if self.editor_tab != EditorTab::CropAndTransform {
                col = col.push(
                    container(
                        row![
                            u_text(format!("Crop preview active ({} × {})", pw, ph))
                                .size(10)
                                .color(p.text_primary),
                            horizontal_space(),
                            button(u_text("Edit").size(10))
                                .padding([2, 6])
                                .style(pill_button_style(p))
                                .on_press(Message::SetEditorTab(EditorTab::CropAndTransform)),
                        ]
                        .align_y(Alignment::Center),
                    )
                    .padding([5, 8])
                    .width(Length::Fill)
                    .style(active_card_style(p)),
                );
            }
        }

        let tab_body: Element<'_, Message> = match self.editor_tab {
            EditorTab::CropAndTransform => self.view_editor_crop_tab(p),
            EditorTab::Adjust => self.view_editor_adjust_tab(p),
            EditorTab::ResizeAndExport => self.view_editor_export_tab(p),
        };

        col = col.push(tab_body);

        if self.edit_pipeline.is_modified() {
            col = col.push(
                u_text(format!(
                    "{} committed operation(s)",
                    self.edit_pipeline.operations().len()
                ))
                .size(10)
                .color(Color::from_rgb8(74, 222, 128)),
            );
        }

        scrollable(col).height(Length::Fill).into()
    }

    fn view_editor_crop_tab(&self, p: UiPalette) -> Element<'_, Message> {
        let (img_w, img_h) = self
            .base_frame
            .as_ref()
            .map(|b| self.edit_pipeline.geometric_dimensions(b.width, b.height))
            .unwrap_or((1, 1));
        let (cx, cy, cw, ch) = self.interactive_crop_rect.unwrap_or((0, 0, img_w, img_h));

        let aspect_btn = |preset: AspectRatioPreset| {
            button(u_text(preset.label()).size(10))
                .padding([4, 6])
                .style(pill_toggle_style(p, self.crop_aspect == preset))
                .on_press(Message::SetCropAspect(preset))
        };

        column![
            container(
                column![
                    u_text("Transform").size(12).color(p.text_primary),
                    row![
                        tip(
                            button(icon(IconKind::RotateCcw, 15.0))
                                .width(Length::Fill)
                                .padding([6, 6])
                                .style(pill_button_style(p))
                                .on_press(Message::ApplyEdit(EditOperation::Rotate90Ccw)),
                            "Rotate 90° Counter-Clockwise",
                            tooltip::Position::Top,
                        ),
                        tip(
                            button(icon(IconKind::RotateCw, 15.0))
                                .width(Length::Fill)
                                .padding([6, 6])
                                .style(pill_button_style(p))
                                .on_press(Message::ApplyEdit(EditOperation::Rotate90Cw)),
                            "Rotate 90° Clockwise (Ctrl+R)",
                            tooltip::Position::Top,
                        ),
                        tip(
                            button(icon(IconKind::Rotate180, 15.0))
                                .width(Length::Fill)
                                .padding([6, 6])
                                .style(pill_button_style(p))
                                .on_press(Message::ApplyEdit(EditOperation::Rotate180)),
                            "Rotate 180°",
                            tooltip::Position::Top,
                        ),
                        tip(
                            button(icon(IconKind::FlipH, 15.0))
                                .width(Length::Fill)
                                .padding([6, 6])
                                .style(pill_button_style(p))
                                .on_press(Message::ApplyEdit(EditOperation::FlipHorizontal)),
                            "Flip Horizontal",
                            tooltip::Position::Top,
                        ),
                        tip(
                            button(icon(IconKind::FlipV, 15.0))
                                .width(Length::Fill)
                                .padding([6, 6])
                                .style(pill_button_style(p))
                                .on_press(Message::ApplyEdit(EditOperation::FlipVertical)),
                            "Flip Vertical",
                            tooltip::Position::Top,
                        ),
                    ]
                    .spacing(4),
                ]
                .spacing(6),
            )
            .padding(10)
            .width(Length::Fill)
            .style(card_style(p)),
            container(
                column![
                    row![
                        u_text("Crop Box (non-destructive)").size(12).color(p.text_primary),
                        horizontal_space(),
                        checkbox("Overlay", self.crop_overlay_enabled)
                            .on_toggle(Message::ToggleCropOverlay)
                            .text_size(11),
                    ]
                    .align_y(Alignment::Center),
                    row![
                        aspect_btn(AspectRatioPreset::Freeform),
                        aspect_btn(AspectRatioPreset::Square1x1),
                        aspect_btn(AspectRatioPreset::Standard4x3),
                        aspect_btn(AspectRatioPreset::Photo3x2),
                    ]
                    .spacing(4),
                    row![
                        aspect_btn(AspectRatioPreset::Widescreen16x9),
                        aspect_btn(AspectRatioPreset::Portrait9x16),
                        aspect_btn(AspectRatioPreset::Portrait4x5),
                    ]
                    .spacing(4),
                    ScrubNumber::new("X", cx, 0, img_w.saturating_sub(1), Message::ScrubCropX),
                    ScrubNumber::new("Y", cy, 0, img_h.saturating_sub(1), Message::ScrubCropY),
                    ScrubNumber::new("W", cw, 16, img_w, Message::ScrubCropW),
                    ScrubNumber::new("H", ch, 16, img_h, Message::ScrubCropH),
                    row![
                        tip(
                            button(u_text("Full Frame").size(11))
                                .width(Length::Fill)
                                .padding([6, 8])
                                .style(pill_button_style(p))
                                .on_press(Message::ResetCropBoxToFull),
                            "Reset crop selection to full image",
                            tooltip::Position::Top,
                        ),
                        tip(
                            button(u_text("Apply Crop").size(11))
                                .width(Length::Fill)
                                .padding([6, 8])
                                .style(accent_button_style(p))
                                .on_press(Message::CommitCrop),
                            "Commit crop to undo stack (Enter)",
                            tooltip::Position::Top,
                        ),
                    ]
                    .spacing(6),
                    u_text("Switch to Adjust or Export to preview your crop live without committing.")
                        .size(10)
                        .color(p.text_muted),
                ]
                .spacing(7),
            )
            .padding(10)
            .width(Length::Fill)
            .style(card_style(p)),
        ]
        .spacing(10)
        .into()
    }

    fn view_editor_adjust_tab(&self, p: UiPalette) -> Element<'_, Message> {
        let adj = self.edit_pipeline.adjustments();

        let slider_row = |label: &'static str,
                          val: i32,
                          min: i32,
                          max: i32,
                          on_change: fn(i32) -> Message| {
            column![
                row![
                    u_text(label).size(11).color(p.text_primary),
                    horizontal_space(),
                    u_text(format!("{:+}", val)).size(11).color(p.text_muted),
                ],
                slider(min..=max, val, on_change).width(Length::Fill),
            ]
            .spacing(2)
        };

        column![
            container(
                column![
                    row![
                        u_text("Color & Tone (Live)").size(12).color(p.text_primary),
                        horizontal_space(),
                        button(u_text("Reset").size(10))
                            .padding([3, 8])
                            .style(pill_button_style(p))
                            .on_press_maybe(
                                (!adj.is_identity()).then_some(Message::ResetAdjustments)
                            ),
                    ]
                    .align_y(Alignment::Center),
                    slider_row("Brightness", adj.brightness, -100, 100, Message::SetBrightness),
                    slider_row("Contrast", adj.contrast, -100, 100, Message::SetContrast),
                    slider_row("Saturation", adj.saturation, -100, 100, Message::SetSaturation),
                    slider_row("Temperature", adj.temperature, -100, 100, Message::SetTemperature),
                    column![
                        row![
                            u_text("Sharpen").size(11).color(p.text_primary),
                            horizontal_space(),
                            u_text(format!("{}", adj.sharpen)).size(11).color(p.text_muted),
                        ],
                        slider(0..=100, adj.sharpen, Message::SetSharpen).width(Length::Fill),
                    ]
                    .spacing(2),
                ]
                .spacing(8),
            )
            .padding(10)
            .width(Length::Fill)
            .style(card_style(p)),
            container(
                column![
                    u_text("Quick Filters").size(12).color(p.text_primary),
                    row![
                        button(u_text("Grayscale").size(11))
                            .width(Length::Fill)
                            .padding([6, 6])
                            .style(tab_button_style(p, adj.grayscale))
                            .on_press(Message::ToggleGrayscale),
                        button(u_text("Invert").size(11))
                            .width(Length::Fill)
                            .padding([6, 6])
                            .style(tab_button_style(p, adj.invert))
                            .on_press(Message::ToggleInvert),
                    ]
                    .spacing(6),
                    tip(
                        button(u_text("Auto-Enhance Levels").size(11))
                            .width(Length::Fill)
                            .padding([6, 8])
                            .style(tab_button_style(p, adj.auto_enhance))
                            .on_press(Message::ToggleAutoEnhance),
                        "1%–99% histogram contrast stretch",
                        tooltip::Position::Top,
                    ),
                ]
                .spacing(6),
            )
            .padding(10)
            .width(Length::Fill)
            .style(card_style(p)),
        ]
        .spacing(10)
        .into()
    }

    fn view_editor_export_tab(&self, p: UiPalette) -> Element<'_, Message> {
        let cur_w = self.active_frame.as_ref().map(|f| f.width).unwrap_or(0);
        let cur_h = self.active_frame.as_ref().map(|f| f.height).unwrap_or(0);

        let filter_row = ResampleFilter::ALL.into_iter().fold(row![].spacing(4), |r, flt| {
            r.push(tip(
                button(u_text(format!("{}", flt)).size(10))
                    .padding([4, 5])
                    .style(pill_toggle_style(p, self.resize_filter == flt))
                    .on_press(Message::SetResizeFilter(flt)),
                filter_tooltip(flt),
                tooltip::Position::Top,
            ))
        });

        let fmt_btn = |fmt: ExportFormatChoice| {
            tip(
                button(u_text(fmt.label()).size(10))
                    .width(Length::Fill)
                    .padding([5, 3])
                    .style(pill_toggle_style(p, self.export_format == fmt))
                    .on_press(Message::SetExportFormat(fmt)),
                format_tooltip(fmt),
                tooltip::Position::Top,
            )
        };

        let pct_btn = |pct: u32, hint: &'static str| {
            tip(
                button(u_text(format!("{}%", pct)).size(10))
                    .width(Length::Fill)
                    .padding([4, 2])
                    .style(pill_button_style(p))
                    .on_press(Message::ApplyResizePercent(pct)),
                hint,
                tooltip::Position::Top,
            )
        };

        let mut export_card = column![
            u_text("Export Format").size(12).color(p.text_primary),
            row![
                fmt_btn(ExportFormatChoice::Png),
                fmt_btn(ExportFormatChoice::Jpeg),
                fmt_btn(ExportFormatChoice::WebP),
                fmt_btn(ExportFormatChoice::Tiff),
                fmt_btn(ExportFormatChoice::Qoi),
            ]
            .spacing(4),
        ]
        .spacing(8);

        if self.export_format.uses_lossy_quality() {
            export_card = export_card.push(
                ScrubNumber::new(
                    "JPEG Quality",
                    self.export_quality as u32,
                    1,
                    100,
                    Message::SetExportQuality,
                )
                .with_suffix("%")
                .with_step(0.5),
            );
        }

        export_card = export_card
            .push(
                u_text(format!(
                    "Output: {} × {} px  ·  .{}",
                    cur_w,
                    cur_h,
                    self.export_format.extension()
                ))
                .size(11)
                .color(p.text_muted),
            )
            .push(
                button(
                    u_text(format!("Export as {} (Ctrl+S)", self.export_format.label())).size(12),
                )
                .width(Length::Fill)
                .padding([8, 10])
                .style(accent_button_style(p))
                .on_press(Message::RequestSaveAs),
            );

        column![
            container(
                column![
                    u_text("Resize").size(12).color(p.text_primary),
                    row![
                        pct_btn(25, "Scale down to 25%"),
                        pct_btn(50, "Scale down to 50%"),
                        pct_btn(75, "Scale down to 75%"),
                        pct_btn(100, "Reset to original 100% dimensions"),
                        pct_btn(200, "Upscale to 200%"),
                    ]
                    .spacing(3),
                    ScrubNumber::new("Width", self.resize_w_val, 16, 16384, Message::ScrubResizeW),
                    ScrubNumber::new("Height", self.resize_h_val, 16, 16384, Message::ScrubResizeH),
                    checkbox("Keep Aspect Ratio", self.resize_keep_aspect)
                        .on_toggle(Message::ToggleKeepAspect)
                        .text_size(11),
                    u_text("Resample Filter (hover for info)")
                        .size(11)
                        .color(p.text_muted),
                    filter_row,
                    button(u_text("Apply Resize").size(11))
                        .width(Length::Fill)
                        .padding([6, 8])
                        .style(accent_button_style(p))
                        .on_press(Message::ApplyResize),
                ]
                .spacing(7),
            )
            .padding(10)
            .width(Length::Fill)
            .style(card_style(p)),
            container(export_card)
                .padding(10)
                .width(Length::Fill)
                .style(card_style(p)),
        ]
        .spacing(10)
        .into()
    }

    fn view_ocr_panel(&self, p: UiPalette) -> Element<'_, Message> {
        let mut col = Column::new().spacing(8);
        col = col.push(u_text("Live Text OCR (AR/EN)").size(14).color(p.text_primary));

        col = col.push(
            button(u_text(format!("Lang: {}", self.config.ocr_language)).size(11))
                .width(Length::Fill)
                .padding([5, 8])
                .style(pill_button_style(p))
                .on_press(Message::CycleOcrLanguage),
        );

        col = col.push(
            row![
                button(u_text("Run OCR").size(11))
                    .width(Length::Fill)
                    .padding([6, 8])
                    .style(accent_button_style(p))
                    .on_press(Message::RunOcrCurrent),
                button(u_text("Cancel").size(11))
                    .padding([6, 8])
                    .style(pill_button_style(p))
                    .on_press(Message::CancelOcr),
            ]
            .spacing(4),
        );

        if self.ocr_running {
            col = col.push(
                u_text("Running Tesseract LSTM OCR...")
                    .size(11)
                    .color(p.accent),
            );
        }

        if let Some(res) = &self.ocr_result {
            col = col.push(
                u_text(format!(
                    "{} block(s) in {} ms · Click or drag text on image",
                    res.blocks.len(),
                    res.inference_ms
                ))
                .size(10)
                .color(p.text_muted),
            );

            col = col.push(
                row![
                    button(u_text("Copy All").size(11))
                        .width(Length::Fill)
                        .padding([5, 8])
                        .style(pill_button_style(p))
                        .on_press(Message::CopyAllOcrText),
                    button(u_text("Searchable PDF").size(11))
                        .width(Length::Fill)
                        .padding([5, 8])
                        .style(accent_button_style(p))
                        .on_press(Message::RequestExportSearchablePdf),
                ]
                .spacing(4),
            );

            for block in &res.blocks {
                let active = self.selected_ocr_block == Some(block.id);
                let dir_badge = if block.is_rtl { "RTL · عربي" } else { "LTR" };

                let card = container(
                    column![
                        row![
                            u_text(format!("#{} ({})", block.id, dir_badge))
                                .size(10)
                                .color(p.text_muted),
                            horizontal_space(),
                            u_text(format!("{:.0}%", block.confidence * 100.0))
                                .size(10)
                                .color(p.text_muted),
                        ],
                        button(
                            u_text(&block.text_visual_display)
                                .size(13)
                                .wrapping(Wrapping::WordOrGlyph),
                        )
                        .width(Length::Fill)
                        .padding([6, 8])
                        .style(pill_button_style(p))
                        .on_press(Message::OcrSelectBlockWords(block.id)),
                    ]
                    .spacing(3),
                )
                .padding(6)
                .width(Length::Fill)
                .style(card_toggle_style(p, active));

                col = col.push(card);
            }
        }

        scrollable(col).height(Length::Fill).into()
    }
}
