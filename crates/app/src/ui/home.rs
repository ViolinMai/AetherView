use crate::app::messages::{HomeCatalogFilter, HomeTab, MangaWorkSummary, Message};
use crate::app::AetherApp;
use crate::icons::{icon, IconKind};
use crate::theme::{
    canvas_backdrop_style, floating_item_style, grouped_card_style, hairline_style,
    icon_button_style, menu_row_style, pill_button_style, pill_toggle_style, sidebar_style,
    UiPalette,
};
use crate::ui::tip;
use iced::alignment::{Horizontal, Vertical};
use iced::widget::text::Wrapping;
use iced::widget::{
    button, column, container, horizontal_space, image as iced_image, mouse_area, row, scrollable,
    text_input, vertical_space, Column, Row,
};
use iced::{Alignment, Background, Border, Color, ContentFit, Element, Length};
use std::path::{Path, PathBuf};

pub const HOME_SIDEBAR_WIDTH: f32 = 256.0;

impl AetherApp {
    /// Seamless 1:1 Panels-style split shell on pure OLED `#000000` black.
    /// Zero outer borders, zero detached top bar.
    pub fn view_home_split_shell<'a>(
        &'a self,
        main_content: Element<'a, Message>,
    ) -> Element<'a, Message> {
        let p = self.palette;

        let mut root_row = Row::new().width(Length::Fill).height(Length::Fill);

        if !self.home_sidebar_collapsed {
            root_row = root_row
                .push(self.view_home_sidebar(p))
                .push(
                    container(vertical_space())
                        .width(Length::Fixed(1.0))
                        .height(Length::Fill)
                        .style(move |_| container::Style {
                            background: Some(Background::Color(if p.is_light {
                                p.divider
                            } else {
                                Color::from_rgb8(28, 28, 30)
                            })),
                            ..Default::default()
                        }),
                );
        }

        let right_pane = if let Some(err) = &self.error_banner {
            column![
                container(
                    row![
                        self.txt(format!("Error: {}", err))
                            .size(12)
                            .wrapping(Wrapping::None)
                            .color(Color::from_rgb8(254, 202, 202)),
                        horizontal_space(),
                    ]
                    .padding([6, 16]),
                )
                .width(Length::Fill)
                .style(|_| container::Style {
                    background: Some(Background::Color(Color::from_rgb8(127, 29, 29))),
                    ..Default::default()
                }),
                main_content,
            ]
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
        } else {
            main_content
        };

        root_row
            .push(
                container(right_pane)
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .style(canvas_backdrop_style(p)),
            )
            .into()
    }

    fn view_home_sidebar(&self, p: UiPalette) -> Element<'_, Message> {
        let top_controls = row![
            tip(
                button(icon(IconKind::SidebarMenu, 16.0))
                    .padding([6, 7])
                    .style(icon_button_style(p))
                    .on_press(Message::ToggleHomeSidebar),
                "Collapse Sidebar",
                iced::widget::tooltip::Position::Bottom,
            ),
            horizontal_space(),
            tip(
                button(icon(IconKind::Refresh, 15.0))
                    .padding([6, 7])
                    .style(icon_button_style(p))
                    .on_press(Message::RefreshHomeLibrary),
                "Sync with Find & Reload Library",
                iced::widget::tooltip::Position::Bottom,
            ),
            tip(
                button(icon(IconKind::Settings, 15.0))
                    .padding([6, 7])
                    .style(icon_button_style(p))
                    .on_press(Message::ToggleSettingsModal),
                "Settings, Fonts & Server (Ctrl+Alt+S)",
                iced::widget::tooltip::Position::Bottom,
            ),
        ]
        .spacing(4)
        .align_y(Alignment::Center);

        let is_reading_now = self.content_type == crate::app::messages::ActiveContentType::None
            && self.home_tab == HomeTab::ReadingNow;
        let is_favorites = self.content_type == crate::app::messages::ActiveContentType::None
            && self.home_tab == HomeTab::Favorites;
        let is_search = self.content_type == crate::app::messages::ActiveContentType::None
            && self.home_tab == HomeTab::Search;
        let is_all_manga = self.content_type == crate::app::messages::ActiveContentType::None
            && self.home_tab == HomeTab::AllManga
            && self.home_selected_root.is_none();
        let is_history = self.content_type == crate::app::messages::ActiveContentType::None
            && self.home_tab == HomeTab::History;

        let menu_row = |ico: IconKind, label: &'static str, active: bool, msg: Message| {
            let txt: Element<'_, Message> = if active {
                self.txt_semi(label).size(14).color(p.text_primary).into()
            } else {
                self.txt(label).size(14).color(p.text_primary).into()
            };
            button(
                row![icon(ico, 15.0), txt, horizontal_space()]
                    .spacing(11)
                    .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .padding([9, 12])
            .style(menu_row_style(p, active))
            .on_press(msg)
        };

        let menu_group = container(
            column![
                menu_row(
                    IconKind::Book,
                    "Reading Now",
                    is_reading_now,
                    Message::SetHomeTab(HomeTab::ReadingNow),
                ),
                self.sidebar_row_divider(p),
                menu_row(
                    IconKind::StarOutline,
                    "Favorites",
                    is_favorites,
                    Message::SetHomeTab(HomeTab::Favorites),
                ),
                self.sidebar_row_divider(p),
                menu_row(
                    IconKind::Search,
                    "Search",
                    is_search,
                    Message::SetHomeTab(HomeTab::Search),
                ),
                self.sidebar_row_divider(p),
                menu_row(
                    IconKind::Library,
                    "All Manga",
                    is_all_manga,
                    Message::SelectMangaRoot(None),
                ),
                self.sidebar_row_divider(p),
                menu_row(
                    IconKind::Check,
                    "History",
                    is_history,
                    Message::SetHomeTab(HomeTab::History),
                ),
            ]
            .spacing(1),
        )
        .width(Length::Fill)
        .padding(4)
        .style(grouped_card_style(p));

        // Collapsible Pinned section — ALWAYS visible so uncollapsing always works!
        let pinned_works = self.tracker.pinned_folders_sorted();
        let pinned_header = button(
            row![
                self.txt_semi("Pinned").size(15).color(p.text_primary),
                horizontal_space(),
                icon(
                    if self.home_pinned_expanded {
                        IconKind::ChevronDown
                    } else {
                        IconKind::ChevronRight
                    },
                    13.0,
                ),
            ]
            .align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .padding([4, 6])
        .style(icon_button_style(p))
        .on_press(Message::ToggleHomePinnedExpanded);

        let mut pinned_section = Column::new().spacing(6).push(pinned_header);
        if self.home_pinned_expanded && !pinned_works.is_empty() {
            let mut col = Column::new().spacing(1);
            for (idx, pf) in pinned_works.iter().enumerate() {
                if idx > 0 {
                    col = col.push(self.sidebar_row_divider(p));
                }
                let path = PathBuf::from(&pf.folder_path);
                let is_open = self
                    .library_root
                    .as_ref()
                    .map(|r| aether_core::LibraryTracker::canonical_folder_key(r) == pf.folder_path)
                    .unwrap_or(false);
                col = col.push(
                    row![
                        button(
                            row![
                                icon(IconKind::PinFilled, 12.0),
                                self.txt(Self::truncate_home_title(&pf.display_name, 19))
                                    .size(13)
                                    .color(p.text_primary)
                                    .wrapping(Wrapping::None),
                                horizontal_space(),
                            ]
                            .spacing(9)
                            .align_y(Alignment::Center),
                        )
                        .width(Length::Fill)
                        .padding([8, 10])
                        .style(menu_row_style(p, is_open))
                        .on_press(Message::OpenTrackedSeries {
                            folder_path: path.clone(),
                            resume_directly: false,
                        }),
                        tip(
                            button(icon(IconKind::Close, 11.0))
                                .padding([6, 6])
                                .style(icon_button_style(p))
                                .on_press(Message::TogglePinFolder(path)),
                            "Unpin",
                            iced::widget::tooltip::Position::Right,
                        ),
                    ]
                    .spacing(2)
                    .align_y(Alignment::Center),
                );
            }
            pinned_section = pinned_section.push(
                container(col)
                    .width(Length::Fill)
                    .padding(4)
                    .style(grouped_card_style(p)),
            );
        }

        // Collapsible Folders / Libraries section — each folder filters All Manga to that root!
        let lib_header = button(
            row![
                self.txt_semi("Folders").size(15).color(p.text_primary),
                horizontal_space(),
                icon(
                    if self.home_libraries_expanded {
                        IconKind::ChevronDown
                    } else {
                        IconKind::ChevronRight
                    },
                    13.0,
                ),
            ]
            .align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .padding([4, 6])
        .style(icon_button_style(p))
        .on_press(Message::ToggleHomeLibrariesExpanded);

        let mut lib_section = Column::new().spacing(6).push(lib_header);
        if self.home_libraries_expanded {
            let all_roots = self.all_manga_roots();
            let mut col = Column::new().spacing(1);
            for (idx, root_path) in all_roots.iter().enumerate() {
                if idx > 0 {
                    col = col.push(self.sidebar_row_divider(p));
                }
                let name = root_path
                    .file_name()
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or_else(|| root_path.to_string_lossy().to_string());
                let is_find = self.find_manga_roots.contains(root_path);
                let is_local = self
                    .config
                    .manga_root_folders
                    .iter()
                    .any(|r| r == root_path);
                let is_selected_root = self.content_type
                    == crate::app::messages::ActiveContentType::None
                    && self.home_tab == HomeTab::AllManga
                    && self.home_selected_root.as_ref() == Some(root_path);

                let mut item_row = row![
                    button(
                        row![
                            icon(IconKind::OpenFolder, 14.0),
                            self.txt(Self::truncate_home_title(&name, 16))
                                .size(13)
                                .color(p.text_primary)
                                .wrapping(Wrapping::None),
                            horizontal_space(),
                            self.txt(if is_find { "Synced" } else { "Local" })
                                .size(11)
                                .color(p.text_muted),
                        ]
                        .spacing(9)
                        .align_y(Alignment::Center),
                    )
                    .width(Length::Fill)
                    .padding([8, 10])
                    .style(menu_row_style(p, is_selected_root))
                    .on_press(Message::SelectMangaRoot(Some(root_path.clone()))),
                ]
                .spacing(2)
                .align_y(Alignment::Center);

                if is_local && !is_find {
                    item_row = item_row.push(tip(
                        button(icon(IconKind::Close, 11.0))
                            .padding([6, 6])
                            .style(icon_button_style(p))
                            .on_press(Message::RemoveMangaRootFolder(root_path.clone())),
                        "Remove Folder",
                        iced::widget::tooltip::Position::Right,
                    ));
                }
                col = col.push(item_row);
            }

            if !all_roots.is_empty() {
                col = col.push(self.sidebar_row_divider(p));
            }
            col = col.push(
                button(
                    row![
                        icon(IconKind::PlusFolder, 14.0),
                        self.txt_med("Add Manga Folder")
                            .size(13)
                            .color(p.accent),
                        horizontal_space(),
                    ]
                    .spacing(9)
                    .align_y(Alignment::Center),
                )
                .width(Length::Fill)
                .padding([8, 10])
                .style(menu_row_style(p, false))
                .on_press(Message::AddMangaRootFolder),
            );

            lib_section = lib_section.push(
                container(col)
                    .width(Length::Fill)
                    .padding(4)
                    .style(grouped_card_style(p)),
            );
        }

        // Bottom borderless quick-open card
        let quick_open = container(
            column![
                button(
                    row![
                        icon(IconKind::OpenFile, 14.0),
                        self.txt("Open File")
                            .size(13)
                            .color(p.text_primary)
                            .wrapping(Wrapping::None),
                        horizontal_space(),
                    ]
                    .spacing(9)
                    .align_y(Alignment::Center),
                )
                .width(Length::Fill)
                .padding([9, 12])
                .style(menu_row_style(p, false))
                .on_press(Message::RequestOpenFiles),
                self.sidebar_row_divider(p),
                button(
                    row![
                        icon(IconKind::OpenFolder, 14.0),
                        self.txt("Open Folder")
                            .size(13)
                            .color(p.text_primary)
                            .wrapping(Wrapping::None),
                        horizontal_space(),
                    ]
                    .spacing(9)
                    .align_y(Alignment::Center),
                )
                .width(Length::Fill)
                .padding([9, 12])
                .style(menu_row_style(p, false))
                .on_press(Message::RequestOpenDirectory),
            ]
            .spacing(1),
        )
        .width(Length::Fill)
        .padding(4)
        .style(grouped_card_style(p));

        let mut sidebar_inner = Column::new()
            .spacing(18)
            .push(top_controls)
            .push(
                row![
                    self.txt_bold("Menu").size(32).color(p.text_primary),
                    horizontal_space(),
                ]
                .padding([0, 4]),
            )
            .push(menu_group)
            .push(pinned_section)
            .push(lib_section);

        if self.manga_server_running {
            sidebar_inner = sidebar_inner.push(
                container(
                    button(
                        row![
                            container(row![])
                                .width(Length::Fixed(7.0))
                                .height(Length::Fixed(7.0))
                                .style(|_| container::Style {
                                    background: Some(Background::Color(Color::from_rgb8(48, 209, 88))),
                                    border: Border {
                                        radius: 4.0.into(),
                                        ..Default::default()
                                    },
                                    ..Default::default()
                                }),
                            column![
                                self.txt_med("LAN Server Live")
                                    .size(12)
                                    .color(p.text_primary),
                                self.txt(&self.manga_server_url)
                                    .size(11)
                                    .color(p.accent)
                                    .wrapping(Wrapping::None),
                            ]
                            .spacing(1),
                            horizontal_space(),
                        ]
                        .spacing(9)
                        .align_y(Alignment::Center),
                    )
                    .width(Length::Fill)
                    .padding([8, 10])
                    .style(menu_row_style(p, false))
                    .on_press(Message::CopyMangaServerUrl),
                )
                .width(Length::Fill)
                .padding(2)
                .style(grouped_card_style(p)),
            );
        }

        if self.anonymous_mode {
            sidebar_inner = sidebar_inner.push(
                container(
                    self.txt("Anonymous Mode")
                        .size(12)
                        .color(Color::from_rgb8(255, 214, 10)),
                )
                .width(Length::Fill)
                .padding([9, 12])
                .style(grouped_card_style(p)),
            );
        }

        container(
            column![
                scrollable(sidebar_inner).height(Length::Fill),
                quick_open,
            ]
            .spacing(14)
            .height(Length::Fill),
        )
        .width(Length::Fixed(HOME_SIDEBAR_WIDTH))
        .height(Length::Fill)
        .padding([14, 14])
        .style(sidebar_style(p))
        .into()
    }

    fn sidebar_row_divider(&self, p: UiPalette) -> Element<'_, Message> {
        container(horizontal_space())
            .width(Length::Fill)
            .height(Length::Fixed(1.0))
            .padding([0, 10])
            .style(hairline_style(p))
            .into()
    }

    pub fn view_home_main(&self) -> Element<'_, Message> {
        let p = self.palette;
        let top_bar_strip: Element<'_, Message> = if self.home_sidebar_collapsed {
            row![
                tip(
                    button(icon(IconKind::SidebarMenu, 16.0))
                        .padding([6, 8])
                        .style(icon_button_style(p))
                        .on_press(Message::ToggleHomeSidebar),
                    "Show Sidebar",
                    iced::widget::tooltip::Position::Bottom,
                ),
                horizontal_space(),
                tip(
                    button(icon(IconKind::Refresh, 15.0))
                        .padding([6, 8])
                        .style(icon_button_style(p))
                        .on_press(Message::RefreshHomeLibrary),
                    "Sync with Find",
                    iced::widget::tooltip::Position::Bottom,
                ),
                tip(
                    button(icon(IconKind::Settings, 15.0))
                        .padding([6, 8])
                        .style(icon_button_style(p))
                        .on_press(Message::ToggleSettingsModal),
                    "Settings (Ctrl+Alt+S)",
                    iced::widget::tooltip::Position::Bottom,
                ),
            ]
            .spacing(6)
            .align_y(Alignment::Center)
            .padding([12, 34])
            .into()
        } else {
            container(vertical_space())
                .height(Length::Fixed(22.0))
                .into()
        };

        let body: Element<'_, Message> = match self.home_tab {
            HomeTab::ReadingNow => self.view_home_reading_now(p),
            HomeTab::Favorites => self.view_home_favorites(p),
            HomeTab::Search => self.view_home_search(p),
            HomeTab::AllManga => self.view_home_all_manga(p),
            HomeTab::History => self.view_home_history(p),
        };

        column![top_bar_strip, body]
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }

    fn fixed_cover_placeholder(&self, p: UiPalette, ico: IconKind, w: f32, h: f32, r: f32) -> Element<'_, Message> {
        container(icon(ico, (w * 0.28).clamp(16.0, 36.0)))
            .width(Length::Fixed(w))
            .height(Length::Fixed(h))
            .align_x(Horizontal::Center)
            .align_y(Vertical::Center)
            .style(move |_| container::Style {
                background: Some(Background::Color(p.bg_card)),
                border: Border {
                    radius: r.into(),
                    ..Default::default()
                },
                ..Default::default()
            })
            .into()
    }

    fn view_home_reading_now(&self, p: UiPalette) -> Element<'_, Message> {
        let now_secs = aether_core::tracking::current_unix_secs();
        let roots = self.all_manga_roots();
        let resume_items = if roots.is_empty() {
            Vec::new()
        } else {
            self.tracker.in_progress_resume_items_in_roots(&roots)
        };

        let avail_w = (self.window_width
            - if self.home_sidebar_collapsed {
                68.0
            } else {
                HOME_SIDEBAR_WIDTH + 68.0
            })
        .max(360.0);

        let mut content = Column::new()
            .spacing(34)
            .padding([0, 34])
            .width(Length::Fill);

        content = content.push(self.txt_bold("Reading Now").size(34).color(p.text_primary));

        // 1. Pick Up Where You Left Off
        if !resume_items.is_empty() {
            let cols = ((avail_w + 24.0) / 356.0).floor().max(1.0) as usize;
            let mut rows = Column::new().spacing(20);
            for chunk in resume_items.chunks(cols) {
                let mut r = Row::new().spacing(24);
                for item in chunk {
                    let cover = self.home_chapter_covers.get(&item.chapter_path);
                    let when = aether_core::tracking::format_relative_timestamp(
                        item.updated_at,
                        now_secs,
                    );
                    let ratio = if item.total_pages > 0 {
                        ((item.page + 1) as f32 / item.total_pages as f32).clamp(0.0, 1.0)
                    } else {
                        (item.percent as f32 / 100.0).clamp(0.0, 1.0)
                    };
                    let pct_label = if item.total_pages > 0 {
                        format!("{}% · P.{}/{}", item.percent, item.page + 1, item.total_pages)
                    } else {
                        format!("P.{}", item.page + 1)
                    };

                    let thumb: Element<'_, Message> = if let Some((_, _, handle)) = cover {
                        iced_image(handle.clone())
                            .width(Length::Fixed(86.0))
                            .height(Length::Fixed(124.0))
                            .content_fit(ContentFit::Fill)
                            .into()
                    } else {
                        self.fixed_cover_placeholder(p, IconKind::Book, 86.0, 124.0, 10.0)
                    };

                    let fill_p = (ratio * 1000.0).round() as u16;
                    let rest_p = 1000u16.saturating_sub(fill_p);
                    let prog_bar = container(
                        row![
                            container(horizontal_space())
                                .width(Length::FillPortion(fill_p.max(if ratio > 0.0 { 1 } else { 0 })))
                                .height(Length::Fixed(3.5))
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
                                .height(Length::Fixed(3.5)),
                        ]
                        .width(Length::Fill)
                        .height(Length::Fixed(3.5)),
                    )
                    .width(Length::Fixed(196.0))
                    .height(Length::Fixed(3.5))
                    .style(move |_| container::Style {
                        background: Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.14))),
                        border: Border {
                            radius: 2.0.into(),
                            ..Default::default()
                        },
                        ..Default::default()
                    });

                    r = r.push(
                        button(
                            row![
                                thumb,
                                column![
                                    self.txt_bold(Self::truncate_home_title(&item.chapter_title, 22))
                                        .size(15)
                                        .color(p.text_primary)
                                        .wrapping(Wrapping::None),
                                    self.txt(Self::truncate_home_title(&item.folder_name, 24))
                                        .size(13)
                                        .color(p.text_muted)
                                        .wrapping(Wrapping::None),
                                    self.txt(when).size(12).color(p.text_muted),
                                    self.txt_med(pct_label).size(13).color(p.accent),
                                    prog_bar,
                                ]
                                .spacing(5)
                                .width(Length::Fill)
                                .align_x(Alignment::Start),
                            ]
                            .spacing(16)
                            .align_y(Alignment::Center),
                        )
                        .width(Length::Fixed(332.0))
                        .padding(6)
                        .style(floating_item_style(p))
                        .on_press(Message::OpenChapterDirect {
                            folder_path: PathBuf::from(&item.folder_path),
                            chapter_path: item.chapter_path.clone(),
                        }),
                    );
                }
                rows = rows.push(r);
            }

            content = content.push(
                column![
                    self.txt_bold("Pick Up Where You Left Off")
                        .size(22)
                        .color(p.text_primary),
                    rows,
                ]
                .spacing(16),
            );
        }

        // 2. Dynamic Next Up (omitted when empty so sections below move up)
        if !self.home_next_up.is_empty() {
            let cols = ((avail_w + 24.0) / 350.0).floor().max(1.0) as usize;
            let mut rows = Column::new().spacing(20);
            for chunk in self.home_next_up.chunks(cols) {
                let mut r = Row::new().spacing(24);
                for item in chunk {
                    let cover = self.home_chapter_covers.get(&item.chapter_path);
                    let thumb: Element<'_, Message> = if let Some((_, _, handle)) = cover {
                        iced_image(handle.clone())
                            .width(Length::Fixed(86.0))
                            .height(Length::Fixed(124.0))
                            .content_fit(ContentFit::Fill)
                            .into()
                    } else {
                        self.fixed_cover_placeholder(p, IconKind::Play, 86.0, 124.0, 10.0)
                    };

                    r = r.push(
                        button(
                            row![
                                thumb,
                                column![
                                    self.txt_bold(Self::truncate_home_title(&item.chapter_title, 22))
                                        .size(15)
                                        .color(p.text_primary)
                                        .wrapping(Wrapping::None),
                                    self.txt(Self::truncate_home_title(&item.folder_name, 24))
                                        .size(13)
                                        .color(p.text_muted)
                                        .wrapping(Wrapping::None),
                                    self.txt(format!(
                                        "After {}",
                                        Self::truncate_home_title(&item.last_finished_title, 18)
                                    ))
                                    .size(12)
                                    .color(p.text_muted)
                                    .wrapping(Wrapping::None),
                                    self.txt_med("Next Chapter").size(13).color(p.accent),
                                ]
                                .spacing(5)
                                .width(Length::Fill)
                                .align_x(Alignment::Start),
                            ]
                            .spacing(16)
                            .align_y(Alignment::Center),
                        )
                        .width(Length::Fixed(326.0))
                        .padding(6)
                        .style(floating_item_style(p))
                        .on_press(Message::OpenChapterDirect {
                            folder_path: item.folder_path.clone(),
                            chapter_path: item.chapter_path.clone(),
                        }),
                    );
                }
                rows = rows.push(r);
            }

            content = content.push(
                column![
                    self.txt_bold("Next Up").size(22).color(p.text_primary),
                    rows,
                ]
                .spacing(16),
            );
        }

        // 3. New Chapters (Find's exact 7-day window per series)
        if !self.home_new_chapters.is_empty() {
            let cols = ((avail_w + 24.0) / 350.0).floor().max(1.0) as usize;
            let mut rows = Column::new().spacing(20);
            for chunk in self.home_new_chapters.chunks(cols) {
                let mut r = Row::new().spacing(24);
                for nb in chunk {
                    let cover = self.home_chapter_covers.get(&nb.latest_chapter_path);
                    let when = aether_core::tracking::format_relative_timestamp(
                        nb.newest_ts,
                        now_secs,
                    );
                    let thumb: Element<'_, Message> = if let Some((_, _, handle)) = cover {
                        iced_image(handle.clone())
                            .width(Length::Fixed(86.0))
                            .height(Length::Fixed(124.0))
                            .content_fit(ContentFit::Fill)
                            .into()
                    } else {
                        self.fixed_cover_placeholder(p, IconKind::Book, 86.0, 124.0, 10.0)
                    };

                    r = r.push(
                        button(
                            row![
                                thumb,
                                column![
                                    container(
                                        self.txt_bold(&nb.badge).size(10).color(p.accent_text),
                                    )
                                    .padding([2, 7])
                                    .style(move |_| container::Style {
                                        background: Some(Background::Color(p.accent)),
                                        border: Border {
                                            radius: 5.0.into(),
                                            ..Default::default()
                                        },
                                        ..Default::default()
                                    }),
                                    self.txt_bold(Self::truncate_home_title(&nb.headline, 22))
                                        .size(15)
                                        .color(p.text_primary)
                                        .wrapping(Wrapping::None),
                                    self.txt(Self::truncate_home_title(&nb.folder_name, 24))
                                        .size(13)
                                        .color(p.text_muted)
                                        .wrapping(Wrapping::None),
                                    self.txt(when).size(12).color(p.text_muted),
                                ]
                                .spacing(5)
                                .width(Length::Fill)
                                .align_x(Alignment::Start),
                            ]
                            .spacing(16)
                            .align_y(Alignment::Center),
                        )
                        .width(Length::Fixed(326.0))
                        .padding(6)
                        .style(floating_item_style(p))
                        .on_press(Message::OpenTrackedSeries {
                            folder_path: nb.folder_path.clone(),
                            resume_directly: false,
                        }),
                    );
                }
                rows = rows.push(r);
            }

            content = content.push(
                column![
                    row![
                        self.txt_bold("New Chapters").size(22).color(p.text_primary),
                        horizontal_space(),
                        self.txt_med("Last 7 days").size(13).color(p.accent),
                    ]
                    .align_y(Alignment::Center),
                    rows,
                ]
                .spacing(16),
            );
        }

        // 4. Your Manga
        if !self.home_catalog.is_empty() {
            content = content.push(
                column![
                    row![
                        self.txt_bold("Your Manga").size(22).color(p.text_primary),
                        horizontal_space(),
                        button(self.txt_med("See All").size(13).color(p.accent))
                            .padding([4, 6])
                            .style(icon_button_style(p))
                            .on_press(Message::SelectMangaRoot(None)),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                    self.view_manga_poster_grid(p, &self.home_catalog, avail_w),
                ]
                .spacing(16),
            );
        } else if resume_items.is_empty() {
            content = content.push(self.view_empty_library_cta(p));
        }

        content = content.push(vertical_space().height(Length::Fixed(28.0)));

        scrollable(content)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }

    fn view_home_favorites(&self, p: UiPalette) -> Element<'_, Message> {
        let avail_w = (self.window_width
            - if self.home_sidebar_collapsed {
                68.0
            } else {
                HOME_SIDEBAR_WIDTH + 68.0
            })
        .max(360.0);

        let fav_works: Vec<MangaWorkSummary> = self
            .home_catalog
            .iter()
            .filter(|w| w.is_favorite)
            .cloned()
            .collect();

        let fav_chapters: Vec<PathBuf> = self
            .find_favorites
            .iter()
            .map(PathBuf::from)
            .filter(|fp| {
                fp.is_file()
                    && crate::app::library::library_item_kind_for_path(fp).is_some()
            })
            .collect();

        let mut content = Column::new()
            .spacing(28)
            .padding([0, 34])
            .width(Length::Fill);

        content = content.push(self.txt_bold("Favorites").size(34).color(p.text_primary));

        if fav_works.is_empty() && fav_chapters.is_empty() {
            content = content.push(
                container(
                    column![
                        icon(IconKind::StarOutline, 32.0),
                        self.txt_semi("No favorites yet")
                            .size(17)
                            .color(p.text_primary),
                        self.txt("Right-click any manga series or chapter and choose Add to Favorites. Synced with Find & Web.")
                            .size(13)
                            .color(p.text_muted),
                    ]
                    .spacing(8)
                    .align_x(Alignment::Center),
                )
                .width(Length::Fill)
                .padding([48, 24])
                .align_x(Horizontal::Center)
                .style(grouped_card_style(p)),
            );
        }

        if !fav_works.is_empty() {
            content = content.push(
                column![
                    self.txt_bold("Series").size(22).color(p.text_primary),
                    self.view_manga_poster_grid(p, &fav_works, avail_w),
                ]
                .spacing(14),
            );
        }

        if !fav_chapters.is_empty() {
            let mut ch_col = Column::new().spacing(8);
            for fp in &fav_chapters {
                let title = fp
                    .file_stem()
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or_default();
                let series_name = fp
                    .parent()
                    .and_then(|d| d.file_name())
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or_default();
                let badge = aether_core::extract_chapter_badge(&title, 0);
                let cover = self.home_chapter_covers.get(fp);
                let thumb: Element<'_, Message> = if let Some((_, _, handle)) = cover {
                    iced_image(handle.clone())
                        .width(Length::Fixed(54.0))
                        .height(Length::Fixed(78.0))
                        .content_fit(ContentFit::Fill)
                        .into()
                } else {
                    self.fixed_cover_placeholder(p, IconKind::Book, 54.0, 78.0, 8.0)
                };
                let folder = fp.parent().map(PathBuf::from).unwrap_or_default();
                ch_col = ch_col.push(
                    row![
                        button(
                            row![
                                thumb,
                                column![
                                    self.txt_bold(Self::truncate_home_title(&title, 42))
                                        .size(15)
                                        .color(p.text_primary)
                                        .wrapping(Wrapping::None),
                                    self.txt(format!("{} · {}", series_name, badge))
                                        .size(13)
                                        .color(p.text_muted)
                                        .wrapping(Wrapping::None),
                                ]
                                .spacing(4)
                                .width(Length::Fill),
                            ]
                            .spacing(14)
                            .align_y(Alignment::Center),
                        )
                        .width(Length::Fill)
                        .padding(8)
                        .style(floating_item_style(p))
                        .on_press(Message::OpenChapterDirect {
                            folder_path: folder,
                            chapter_path: fp.clone(),
                        }),
                        button(icon(IconKind::StarFilled, 14.0))
                            .padding([8, 10])
                            .style(icon_button_style(p))
                            .on_press(Message::ContextToggleFavorite(fp.clone())),
                    ]
                    .align_y(Alignment::Center),
                );
            }
            content = content.push(
                column![
                    self.txt_bold("Chapters").size(22).color(p.text_primary),
                    ch_col,
                ]
                .spacing(12),
            );
        }

        content = content.push(vertical_space().height(Length::Fixed(28.0)));

        scrollable(content)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }

    fn view_home_search(&self, p: UiPalette) -> Element<'_, Message> {
        let q = self.home_search_query.trim().to_lowercase();
        let filtered: Vec<MangaWorkSummary> = self
            .home_catalog
            .iter()
            .filter(|w| {
                q.is_empty()
                    || w.display_name.to_lowercase().contains(&q)
                    || w.root_label.to_lowercase().contains(&q)
            })
            .cloned()
            .collect();

        let avail_w = (self.window_width
            - if self.home_sidebar_collapsed {
                68.0
            } else {
                HOME_SIDEBAR_WIDTH + 68.0
            })
        .max(360.0);

        let content = column![
            self.txt_bold("Search").size(34).color(p.text_primary),
            text_input("Search manga series...", &self.home_search_query)
                .on_input(Message::HomeSearchChanged)
                .padding([10, 14])
                .size(14)
                .style(move |_, _| text_input::Style {
                    background: Background::Color(p.bg_card),
                    border: Border {
                        color: Color::TRANSPARENT,
                        width: 0.0,
                        radius: 10.0.into(),
                    },
                    icon: p.text_muted,
                    placeholder: p.text_muted,
                    value: p.text_primary,
                    selection: p.bg_selected,
                })
                .width(Length::Fixed((avail_w * 0.58).clamp(280.0, 560.0))),
            if filtered.is_empty() {
                Element::from(
                    self.txt("No matching manga found.")
                        .size(14)
                        .color(p.text_muted),
                )
            } else {
                self.view_manga_poster_grid(p, &filtered, avail_w)
            },
        ]
        .spacing(22)
        .padding([0, 34])
        .width(Length::Fill);

        scrollable(content)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }

    fn view_home_all_manga(&self, p: UiPalette) -> Element<'_, Message> {
        let heading = self
            .home_selected_root
            .as_ref()
            .and_then(|r| r.file_name())
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "All Manga".into());

        let filtered: Vec<MangaWorkSummary> = self
            .home_catalog
            .iter()
            .filter(|w| {
                if let Some(root) = &self.home_selected_root {
                    let r_canon = std::fs::canonicalize(root).unwrap_or_else(|_| root.clone());
                    let w_canon = std::fs::canonicalize(&w.folder_path)
                        .unwrap_or_else(|_| w.folder_path.clone());
                    if !w_canon.starts_with(&r_canon) {
                        return false;
                    }
                }
                match self.home_catalog_filter {
                    HomeCatalogFilter::All => true,
                    HomeCatalogFilter::Pinned => w.pinned,
                    HomeCatalogFilter::InProgress => w.has_in_progress,
                    HomeCatalogFilter::Unread => {
                        w.total_chapters == 0 || w.completed_count < w.total_chapters
                    }
                }
            })
            .cloned()
            .collect();

        let avail_w = (self.window_width
            - if self.home_sidebar_collapsed {
                68.0
            } else {
                HOME_SIDEBAR_WIDTH + 68.0
            })
        .max(360.0);

        let filter_pill = |mode: HomeCatalogFilter, label: &'static str| {
            button(self.txt_med(label).size(12))
                .padding([6, 13])
                .style(pill_toggle_style(p, self.home_catalog_filter == mode))
                .on_press(Message::SetHomeCatalogFilter(mode))
        };

        let mut content = column![
            row![
                self.txt_bold(heading).size(34).color(p.text_primary),
                self.txt(format!("{}", filtered.len()))
                    .size(16)
                    .color(p.text_muted),
                horizontal_space(),
                button(
                    row![
                        icon(IconKind::PlusFolder, 14.0),
                        self.txt_med("Add Folder").size(13).color(p.accent),
                    ]
                    .spacing(7)
                    .align_y(Alignment::Center),
                )
                .padding([7, 13])
                .style(pill_button_style(p))
                .on_press(Message::AddMangaRootFolder),
            ]
            .spacing(12)
            .align_y(Alignment::Center),
            row![
                filter_pill(HomeCatalogFilter::All, "All"),
                filter_pill(HomeCatalogFilter::Pinned, "Pinned"),
                filter_pill(HomeCatalogFilter::InProgress, "In Progress"),
                filter_pill(HomeCatalogFilter::Unread, "Unread"),
            ]
            .spacing(8),
        ]
        .spacing(22)
        .padding([0, 34])
        .width(Length::Fill);

        if filtered.is_empty() {
            content = content.push(self.view_empty_library_cta(p));
        } else {
            content = content.push(self.view_manga_poster_grid(p, &filtered, avail_w));
        }

        content = content.push(vertical_space().height(Length::Fixed(28.0)));

        scrollable(content)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }

    fn view_home_history(&self, p: UiPalette) -> Element<'_, Message> {
        let now_secs = aether_core::tracking::current_unix_secs();
        let q = self.history_search_query.trim().to_lowercase();
        let items: Vec<_> = self
            .tracker
            .history_sorted()
            .into_iter()
            .filter(|e| {
                q.is_empty()
                    || e.chapter_title.to_lowercase().contains(&q)
                    || e.folder_name.to_lowercase().contains(&q)
            })
            .collect();

        let mut content = Column::new()
            .spacing(20)
            .padding([0, 34])
            .width(Length::Fill);

        content = content
            .push(
                row![
                    self.txt_bold("History").size(34).color(p.text_primary),
                    self.txt(format!("{}", items.len()))
                        .size(16)
                        .color(p.text_muted),
                    horizontal_space(),
                ]
                .spacing(12)
                .align_y(Alignment::Center),
            )
            .push(
                text_input("Search history...", &self.history_search_query)
                    .on_input(Message::HistorySearchChanged)
                    .padding([9, 14])
                    .size(14)
                    .style(move |_, _| text_input::Style {
                        background: Background::Color(p.bg_card),
                        border: Border {
                            color: Color::TRANSPARENT,
                            width: 0.0,
                            radius: 10.0.into(),
                        },
                        icon: p.text_muted,
                        placeholder: p.text_muted,
                        value: p.text_primary,
                        selection: p.bg_selected,
                    })
                    .width(Length::Fixed(380.0)),
            );

        if items.is_empty() {
            content = content.push(
                container(
                    column![
                        icon(IconKind::Book, 32.0),
                        self.txt_semi("No matching history")
                            .size(17)
                            .color(p.text_primary),
                        self.txt("Chapters you read from your Manga Library stay here with their thumbnails even if deleted.")
                            .size(13)
                            .color(p.text_muted),
                    ]
                    .spacing(8)
                    .align_x(Alignment::Center),
                )
                .width(Length::Fill)
                .padding([48, 24])
                .align_x(Horizontal::Center)
                .style(grouped_card_style(p)),
            );
        } else {
            let mut list_col = Column::new().spacing(8);
            for entry in items.iter().take(200) {
                let exists = Path::new(&entry.chapter_path).exists();
                let when =
                    aether_core::tracking::format_relative_timestamp(entry.read_at, now_secs);
                let badge = aether_core::extract_chapter_badge(&entry.chapter_title, 0);
                let cover = entry
                    .thumb_file
                    .as_ref()
                    .and_then(|tf| self.history_covers.get(tf));

                // NOTE: Fixed-size placeholder uses align_x/align_y (NOT Length::Fill!) to prevent infinite scroll height!
                let thumb: Element<'_, Message> = if let Some((_, _, handle)) = cover {
                    iced_image(handle.clone())
                        .width(Length::Fixed(54.0))
                        .height(Length::Fixed(78.0))
                        .content_fit(ContentFit::Fill)
                        .into()
                } else {
                    self.fixed_cover_placeholder(p, IconKind::Book, 54.0, 78.0, 8.0)
                };

                let status_el: Element<'_, Message> = if entry.completed {
                    self.txt_med(format!("{} · Read", badge))
                        .size(12)
                        .color(Color::from_rgb8(48, 209, 88))
                        .into()
                } else if entry.total_pages > 0 {
                    let pct = (((entry.page + 1).min(entry.total_pages) as f32
                        / entry.total_pages as f32)
                        * 100.0)
                        .round() as u32;
                    self.txt_med(format!(
                        "{} · {}% (P.{}/{})",
                        badge,
                        pct,
                        entry.page + 1,
                        entry.total_pages
                    ))
                    .size(12)
                    .color(p.accent)
                    .into()
                } else {
                    self.txt(format!("{} · P.{}", badge, entry.page + 1))
                        .size(12)
                        .color(p.text_muted)
                        .into()
                };

                let mut right_meta = row![status_el].spacing(10).align_y(Alignment::Center);
                if !exists {
                    right_meta = right_meta.push(
                        container(
                            self.txt_med("Deleted")
                                .size(11)
                                .color(Color::from_rgb8(255, 159, 10)),
                        )
                        .padding([3, 8])
                        .style(move |_| container::Style {
                            background: Some(Background::Color(Color::from_rgba(
                                1.0, 0.62, 0.04, 0.16,
                            ))),
                            border: Border {
                                radius: 6.0.into(),
                                ..Default::default()
                            },
                            ..Default::default()
                        }),
                    );
                }

                let inner = row![
                    thumb,
                    column![
                        self.txt_bold(Self::truncate_home_title(&entry.chapter_title, 42))
                            .size(15)
                            .color(if exists { p.text_primary } else { p.text_muted })
                            .wrapping(Wrapping::None),
                        self.txt(Self::truncate_home_title(&entry.folder_name, 42))
                            .size(13)
                            .color(p.text_muted)
                            .wrapping(Wrapping::None),
                        self.txt(when).size(12).color(p.text_muted),
                    ]
                    .spacing(4)
                    .width(Length::Fill),
                    right_meta,
                ]
                .spacing(14)
                .align_y(Alignment::Center);

                if exists {
                    list_col = list_col.push(
                        button(inner)
                            .width(Length::Fill)
                            .padding(8)
                            .style(floating_item_style(p))
                            .on_press(Message::OpenChapterDirect {
                                folder_path: PathBuf::from(&entry.folder_key),
                                chapter_path: PathBuf::from(&entry.chapter_path),
                            }),
                    );
                } else {
                    list_col = list_col.push(container(inner).width(Length::Fill).padding(8));
                }
            }
            content = content.push(list_col);
        }

        content = content.push(vertical_space().height(Length::Fixed(28.0)));

        scrollable(content)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }

    fn view_manga_poster_grid<'a>(
        &'a self,
        p: UiPalette,
        works: &[MangaWorkSummary],
        avail_w: f32,
    ) -> Element<'a, Message> {
        let cover_w: f32 = 192.0;
        let cover_h: f32 = 272.0;
        let item_w: f32 = cover_w + 12.0;
        let gap: f32 = 20.0;
        let cols = ((avail_w + gap) / (item_w + gap)).floor().max(1.0) as usize;

        let mut grid = Column::new().spacing(24);
        for chunk in works.chunks(cols) {
            let mut r = Row::new().spacing(gap);
            for work in chunk {
                let poster: Element<'_, Message> =
                    if let Some((_, _, handle)) = self.home_series_covers.get(&work.folder_key) {
                        iced_image(handle.clone())
                            .width(Length::Fixed(cover_w))
                            .height(Length::Fixed(cover_h))
                            .content_fit(ContentFit::Fill)
                            .into()
                    } else {
                        self.fixed_cover_placeholder(p, IconKind::Book, cover_w, cover_h, 12.0)
                    };

                let meta_label = if work.total_chapters > 0 {
                    format!("{}/{} read", work.completed_count, work.total_chapters)
                } else {
                    work.root_label.clone()
                };

                let card = button(
                    column![
                        poster,
                        row![
                            self.txt_bold(Self::truncate_home_title(&work.display_name, 17))
                                .size(15)
                                .color(p.text_primary)
                                .wrapping(Wrapping::None),
                            horizontal_space(),
                            tip(
                                button(icon(
                                    if work.is_favorite {
                                        IconKind::StarFilled
                                    } else if work.pinned {
                                        IconKind::PinFilled
                                    } else {
                                        IconKind::Pin
                                    },
                                    13.0,
                                ))
                                .padding([2, 4])
                                .style(icon_button_style(p))
                                .on_press(Message::TogglePinFolder(work.folder_path.clone())),
                                if work.pinned {
                                    "Unpin Series"
                                } else {
                                    "Pin Series"
                                },
                                iced::widget::tooltip::Position::Top,
                            ),
                        ]
                        .spacing(4)
                        .align_y(Alignment::Center)
                        .width(Length::Fixed(cover_w)),
                        self.txt(meta_label).size(13).color(p.text_muted),
                    ]
                    .spacing(7)
                    .width(Length::Fixed(cover_w)),
                )
                .width(Length::Fixed(item_w))
                .padding(6)
                .style(floating_item_style(p))
                .on_press(Message::OpenTrackedSeries {
                    folder_path: work.folder_path.clone(),
                    resume_directly: false,
                });

                let wrapped = mouse_area(card).on_right_press(Message::OpenSeriesContextMenu {
                    folder_path: work.folder_path.clone(),
                });

                r = r.push(wrapped);
            }
            grid = grid.push(r);
        }

        grid.into()
    }

    fn view_empty_library_cta(&self, p: UiPalette) -> Element<'_, Message> {
        container(
            column![
                icon(IconKind::Book, 36.0),
                self.txt_bold("Your Manga & PDF Reader")
                    .size(21)
                    .color(p.text_primary),
                self.txt("Add a Manga folder, open a PDF/CBZ, or drop any image anywhere to view it instantly.")
                    .size(13)
                    .color(p.text_muted),
                row![
                    button(
                        row![
                            icon(IconKind::PlusFolder, 15.0),
                            self.txt_semi("Add Manga Folder")
                                .size(13)
                                .color(p.accent),
                        ]
                        .spacing(8)
                        .align_y(Alignment::Center),
                    )
                    .padding([10, 18])
                    .style(pill_button_style(p))
                    .on_press(Message::AddMangaRootFolder),
                    button(
                        row![icon(IconKind::OpenFile, 15.0), self.txt("Open File").size(13)]
                            .spacing(8)
                            .align_y(Alignment::Center),
                    )
                    .padding([10, 18])
                    .style(pill_button_style(p))
                    .on_press(Message::RequestOpenFiles),
                ]
                .spacing(12),
            ]
            .spacing(14)
            .align_x(Alignment::Center),
        )
        .width(Length::Fill)
        .padding([52, 24])
        .align_x(Horizontal::Center)
        .style(grouped_card_style(p))
        .into()
    }

    fn truncate_home_title(s: &str, max_chars: usize) -> String {
        let count = s.chars().count();
        if count <= max_chars {
            return s.to_string();
        }
        let head: String = s.chars().take(max_chars.saturating_sub(1)).collect();
        format!("{}…", head)
    }
}
