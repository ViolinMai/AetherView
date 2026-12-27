use crate::app::messages::{ActiveContentType, Message, SidebarTab};
use crate::app::AetherApp;
use crate::icons::{icon, IconKind};
use crate::theme::{
    accent_button_style, card_toggle_style, danger_button_style, pill_button_style,
    pill_toggle_style, sidebar_style, tab_button_style, UiPalette, HEADER_HEIGHT,
    LEFT_SIDEBAR_WIDTH,
};
use crate::ui::{tip, u_text};
use crate::widgets::thumb_list::VirtualThumbList;
use aether_core::ReadingDirection;
use iced::widget::text::Wrapping;
use iced::widget::{
    button, column, container, horizontal_space, row, scrollable, text_input, tooltip, Column,
};
use iced::{Alignment, Element, Length, Padding};

impl AetherApp {
    pub fn view_left_sidebar(&self) -> Element<'_, Message> {
        let p = self.palette;
        let content: Element<'_, Message> = match self.content_type {
            ActiveContentType::Pdf => self.view_pdf_sidebar(p),
            ActiveContentType::Cbz => self.view_cbz_sidebar(p),
            _ => self.view_image_directory_sidebar(p),
        };

        container(content)
            .width(Length::Fixed(LEFT_SIDEBAR_WIDTH))
            .height(Length::Fill)
            .style(sidebar_style(p))
            .padding(Padding {
                top: HEADER_HEIGHT + 8.0,
                right: 8.0,
                bottom: 8.0,
                left: 8.0,
            })
            .into()
    }

    fn chapter_nav_strip(&self, p: UiPalette) -> Option<Element<'_, Message>> {
        if self.library_items.len() <= 1 {
            return None;
        }
        let has_prev = self.prev_chapter_entry().is_some();
        let has_next = self.next_chapter_entry().is_some();
        let cur_num = self.current_library_index.map(|i| i + 1).unwrap_or(1);

        Some(
            row![
                tip(
                    button(u_text("← Prev").size(10))
                        .padding([4, 6])
                        .style(pill_button_style(p))
                        .on_press_maybe(has_prev.then_some(Message::PrevChapter)),
                    "Previous Chapter / File ([)",
                    tooltip::Position::Bottom,
                ),
                horizontal_space(),
                u_text(format!("Ch {}/{}", cur_num, self.library_items.len()))
                    .size(10)
                    .color(p.text_muted),
                horizontal_space(),
                tip(
                    button(u_text("Next →").size(10))
                        .padding([4, 6])
                        .style(pill_button_style(p))
                        .on_press_maybe(has_next.then_some(Message::NextChapter)),
                    "Next Chapter / File (])",
                    tooltip::Position::Bottom,
                ),
            ]
            .align_y(Alignment::Center)
            .into(),
        )
    }

    fn view_image_directory_sidebar(&self, p: UiPalette) -> Element<'_, Message> {
        let count = self.directory_files.len();
        let files = &self.directory_files;
        let thumbs = &self.image_thumbs;

        let list = VirtualThumbList {
            item_count: count,
            active_index: self.current_index,
            scroll_ratio: self.sidebar_scroll_ratio,
            accent_color: p.accent,
            card_color: p.bg_card,
            card_hover_color: p.bg_card_hover,
            text_color: p.text_primary,
            thumb_for: Box::new(move |idx| {
                files
                    .get(idx)
                    .and_then(|path| thumbs.get(path))
                    .map(|(w, h, handle)| (*w, *h, handle.clone()))
            }),
            label_for: Box::new(move |idx| {
                files
                    .get(idx)
                    .and_then(|path| path.file_name())
                    .map(|s| format!("{}. {}", idx + 1, s.to_string_lossy()))
                    .unwrap_or_else(|| format!("{}", idx + 1))
            }),
        };

        let mut col = Column::new().spacing(8).height(Length::Fill);
        if let Some(strip) = self.chapter_nav_strip(p) {
            col = col.push(strip);
        }
        col.push(u_text(format!("Images ({})", count)).size(12).color(p.text_muted))
            .push(Element::from(list))
            .into()
    }

    fn view_pdf_sidebar(&self, p: UiPalette) -> Element<'_, Message> {
        let Some(pdf) = &self.pdf_doc else {
            return u_text("No PDF loaded.").size(12).color(p.text_muted).into();
        };

        let tabs = row![
            button(u_text("Pages").size(11))
                .width(Length::Fill)
                .padding([5, 6])
                .style(tab_button_style(p, self.sidebar_tab == SidebarTab::Pages))
                .on_press(Message::SetSidebarTab(SidebarTab::Pages)),
            button(u_text("TOC").size(11))
                .width(Length::Fill)
                .padding([5, 6])
                .style(tab_button_style(p, self.sidebar_tab == SidebarTab::Outline))
                .on_press(Message::SetSidebarTab(SidebarTab::Outline)),
            button(u_text("Search").size(11))
                .width(Length::Fill)
                .padding([5, 6])
                .style(tab_button_style(p, self.sidebar_tab == SidebarTab::Search))
                .on_press(Message::SetSidebarTab(SidebarTab::Search)),
        ]
        .spacing(4);

        let body: Element<'_, Message> = match self.sidebar_tab {
            SidebarTab::Pages => {
                let total = pdf.page_count();
                let cur = self.pdf_page_index;
                let thumbs = &self.doc_thumbs;
                let page_order = &pdf.page_order;

                let list = VirtualThumbList {
                    item_count: total,
                    active_index: cur,
                    scroll_ratio: self.sidebar_scroll_ratio,
                    accent_color: p.accent,
                    card_color: p.bg_card,
                    card_hover_color: p.bg_card_hover,
                    text_color: p.text_primary,
                    thumb_for: Box::new(move |idx| {
                        thumbs
                            .peek(&idx)
                            .map(|(w, h, handle)| (*w, *h, handle.clone()))
                    }),
                    label_for: Box::new(move |idx| {
                        let orig = page_order.get(idx).copied().unwrap_or((idx + 1) as u32);
                        if orig as usize == idx + 1 {
                            format!("Page {}", idx + 1)
                        } else {
                            format!("P.{} (orig #{})", idx + 1, orig)
                        }
                    }),
                };

                let actions = column![
                    row![
                        text_input("Page #", &self.pdf_page_input)
                            .on_input(Message::PdfJumpToPageInput)
                            .on_submit(Message::PdfJumpSubmit)
                            .size(11)
                            .width(Length::Fill),
                        button(u_text("Go").size(11))
                            .padding([4, 8])
                            .style(pill_button_style(p))
                            .on_press(Message::PdfJumpSubmit),
                    ]
                    .spacing(4)
                    .align_y(Alignment::Center),
                    row![
                        tip(
                            button(icon(IconKind::ChevronUp, 13.0))
                                .padding([4, 8])
                                .style(pill_button_style(p))
                                .on_press(Message::PdfMovePageUp(cur)),
                            "Move Current Page Up",
                            tooltip::Position::Bottom,
                        ),
                        tip(
                            button(icon(IconKind::ChevronDown, 13.0))
                                .padding([4, 8])
                                .style(pill_button_style(p))
                                .on_press(Message::PdfMovePageDown(cur)),
                            "Move Current Page Down",
                            tooltip::Position::Bottom,
                        ),
                        tip(
                            button(icon(IconKind::Trash, 13.0))
                                .padding([4, 8])
                                .style(danger_button_style)
                                .on_press(Message::PdfDeletePage(cur)),
                            "Delete Current Page",
                            tooltip::Position::Bottom,
                        ),
                        horizontal_space(),
                        tip(
                            button(
                                row![icon(IconKind::Save, 12.0), u_text("Save").size(11)]
                                    .spacing(4)
                                    .align_y(Alignment::Center),
                            )
                            .padding([4, 8])
                            .style(pill_toggle_style(p, pdf.is_modified))
                            .on_press(Message::PdfRequestSave),
                            "Save Reordered PDF (Ctrl+S)",
                            tooltip::Position::Bottom,
                        ),
                    ]
                    .spacing(4)
                    .align_y(Alignment::Center),
                ]
                .spacing(6);

                column![actions, Element::from(list)]
                    .spacing(8)
                    .height(Length::Fill)
                    .into()
            }
            SidebarTab::Outline => {
                if self.doc_outline.is_empty() {
                    container(
                        column![
                            icon(IconKind::Outline, 22.0),
                            u_text("No table of contents embedded in this PDF.")
                                .size(11)
                                .color(p.text_muted),
                        ]
                        .spacing(8)
                        .align_x(Alignment::Center),
                    )
                    .width(Length::Fill)
                    .padding(16)
                    .into()
                } else {
                    let mut col = Column::new().spacing(4);
                    for entry in &self.doc_outline {
                        let indent = (entry.level.min(6) as f32) * 10.0;
                        let active = entry.page_index == self.pdf_page_index;
                        let label = format!("{}  ·  {}", entry.title, entry.page_index + 1);
                        col = col.push(
                            container(
                                button(u_text(label).size(11).wrapping(Wrapping::None))
                                    .width(Length::Fill)
                                    .padding([5, 8])
                                    .style(pill_toggle_style(p, active))
                                    .on_press(Message::DocJumpToPage(entry.page_index)),
                            )
                            .padding(Padding {
                                left: indent,
                                ..Default::default()
                            }),
                        );
                    }
                    scrollable(col).height(Length::Fill).into()
                }
            }
            SidebarTab::Search => {
                let mut col = Column::new().spacing(8);
                col = col.push(
                    row![
                        text_input("Search text...", &self.doc_search_query)
                            .on_input(Message::SearchQueryChanged)
                            .on_submit(Message::SearchSubmit)
                            .size(12)
                            .width(Length::Fill),
                        button(icon(IconKind::Search, 14.0))
                            .padding([5, 8])
                            .style(accent_button_style(p))
                            .on_press(Message::SearchSubmit),
                    ]
                    .spacing(4)
                    .align_y(Alignment::Center),
                );

                if self.doc_search_running {
                    col = col.push(u_text("Searching with native MuPDF...").size(11).color(p.accent));
                } else if !self.doc_search_hits.is_empty() {
                    col = col.push(
                        row![
                            u_text(format!(
                                "{} / {} pages",
                                self.doc_search_current + 1,
                                self.doc_search_hits.len()
                            ))
                            .size(11)
                            .color(p.text_muted),
                            horizontal_space(),
                            button(icon(IconKind::ChevronLeft, 13.0))
                                .padding([3, 6])
                                .style(pill_button_style(p))
                                .on_press(Message::SearchPrevHit),
                            button(icon(IconKind::ChevronRight, 13.0))
                                .padding([3, 6])
                                .style(pill_button_style(p))
                                .on_press(Message::SearchNextHit),
                        ]
                        .spacing(4)
                        .align_y(Alignment::Center),
                    );

                    let mut hit_list = Column::new().spacing(4);
                    for (idx, hit) in self.doc_search_hits.iter().enumerate() {
                        let active = idx == self.doc_search_current;
                        hit_list = hit_list.push(
                            container(
                                button(
                                    row![
                                        u_text(format!("Page {}", hit.page_index + 1)).size(11),
                                        horizontal_space(),
                                        u_text(format!("{} match(es)", hit.boxes.len()))
                                            .size(10)
                                            .color(p.text_muted),
                                    ]
                                    .align_y(Alignment::Center),
                                )
                                .width(Length::Fill)
                                .padding([5, 8])
                                .style(pill_button_style(p))
                                .on_press(Message::SearchJumpToHit(idx)),
                            )
                            .style(card_toggle_style(p, active)),
                        );
                    }
                    col = col.push(scrollable(hit_list).height(Length::Fill));
                } else if !self.doc_search_query.trim().is_empty() {
                    col = col.push(
                        u_text("No matches found in scanned page window.")
                            .size(11)
                            .color(p.text_muted),
                    );
                }

                col.into()
            }
        };

        let mut root = Column::new().spacing(8).height(Length::Fill);
        if let Some(strip) = self.chapter_nav_strip(p) {
            root = root.push(strip);
        }
        root.push(tabs).push(body).into()
    }

    fn view_cbz_sidebar(&self, p: UiPalette) -> Element<'_, Message> {
        let Some(cbz) = &self.cbz_doc else {
            return u_text("No CBZ loaded.").size(12).color(p.text_muted).into();
        };

        let dir_label = match self.cbz_direction {
            ReadingDirection::RightToLeft => "Direction: RTL (Manga)",
            ReadingDirection::LeftToRight => "Direction: LTR (Western)",
        };

        let thumbs = &self.doc_thumbs;
        let list = VirtualThumbList {
            item_count: cbz.page_count(),
            active_index: self.cbz_page_index,
            scroll_ratio: self.sidebar_scroll_ratio,
            accent_color: p.accent,
            card_color: p.bg_card,
            card_hover_color: p.bg_card_hover,
            text_color: p.text_primary,
            thumb_for: Box::new(move |idx| {
                thumbs
                    .peek(&idx)
                    .map(|(w, h, handle)| (*w, *h, handle.clone()))
            }),
            label_for: Box::new(move |idx| format!("Page {}", idx + 1)),
        };

        let mut col = Column::new().spacing(8).height(Length::Fill);
        if let Some(strip) = self.chapter_nav_strip(p) {
            col = col.push(strip);
        }
        col.push(
            u_text(format!("Comic Pages ({})", cbz.page_count()))
                .size(12)
                .color(p.text_primary),
        )
        .push(
            button(u_text(dir_label).size(11))
                .width(Length::Fill)
                .padding([5, 8])
                .style(accent_button_style(p))
                .on_press(Message::ToggleReadingDirection),
        )
        .push(Element::from(list))
        .into()
    }
}
