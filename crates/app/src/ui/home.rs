use crate::app::messages::{
    ActiveContentType, ArchiveSubTab, HomeCatalogFilter, HomeTab, LibrarySection,
    MangaWorkSummary, Message,
};
use crate::app::AetherApp;
use crate::icons::{icon, IconKind};
use crate::theme::{
    canvas_backdrop_style, card_more_button_style, floating_item_style, grouped_card_style,
    hairline_style, icon_button_style, menu_row_style, pill_button_style, pill_toggle_style,
    sidebar_style, transparent_button_style, UiPalette,
};
use crate::ui::tip;
use crate::widgets::hover_card::HoverCard;
use crate::widgets::transition_slide::TransitionSlide;
use aether_core::HomeBgFitMode;
use iced::alignment::{Horizontal, Vertical};
use iced::widget::text::Wrapping;
use iced::widget::{
    button, column, container, horizontal_space, image as iced_image, row, scrollable, text_input,
    vertical_space, Column, Row, Stack,
};
use iced::{Alignment, Background, Border, Color, ContentFit, Element, Length};
use std::path::{Path, PathBuf};

pub const HOME_SIDEBAR_WIDTH: f32 = 296.0;

impl AetherApp {
    fn effective_home_sidebar_width(&self) -> f32 {
        if self.home_sidebar_collapsed {
            0.0
        } else if self.window_width < 920.0 {
            236.0
        } else {
            HOME_SIDEBAR_WIDTH
        }
    }

    pub fn view_dark_mode_job_banner(&self, p: UiPalette) -> Option<Element<'_, Message>> {
        let job = self.dark_mode_job.as_ref()?;
        let done = job.done_pages.load(std::sync::atomic::Ordering::Relaxed);
        let total = job.total_pages.load(std::sync::atomic::Ordering::Relaxed);
        let pct = if total > 0 {
            ((done as f32 / total as f32) * 100.0).clamp(0.0, 100.0)
        } else {
            0.0
        };
        let fill_p = (pct * 10.0).round() as u16;
        let rest_p = 1000u16.saturating_sub(fill_p);
        let label = if total > 0 {
            format!(
                "Converting \"{}\" to Dark Mode — {} / {} pages ({:.0}%)",
                Self::truncate_home_title(&job.title, 28),
                done,
                total,
                pct
            )
        } else {
            format!(
                "Preparing Dark Mode for \"{}\"...",
                Self::truncate_home_title(&job.title, 28)
            )
        };
        let bar = container(
            row![
                container(horizontal_space())
                    .width(Length::FillPortion(fill_p.max(1)))
                    .height(Length::Fixed(5.0))
                    .style(move |_| container::Style {
                        background: Some(Background::Color(p.accent)),
                        border: Border {
                            radius: 3.0.into(),
                            ..Default::default()
                        },
                        ..Default::default()
                    }),
                container(horizontal_space())
                    .width(Length::FillPortion(rest_p.max(1)))
                    .height(Length::Fixed(5.0)),
            ]
            .width(Length::Fill)
            .height(Length::Fixed(5.0)),
        )
        .width(Length::Fill)
        .height(Length::Fixed(5.0))
        .style(|_| container::Style {
            background: Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.14))),
            border: Border {
                radius: 3.0.into(),
                ..Default::default()
            },
            ..Default::default()
        });
        Some(
            container(
                column![
                    row![
                        icon(IconKind::Moon, 16.0),
                        self.txt_med(label).size(13).color(p.text_primary),
                        horizontal_space(),
                        button(self.txt_med("Cancel").size(12).color(Color::from_rgb8(255, 105, 97)))
                            .padding([4, 10])
                            .style(pill_button_style(p))
                            .on_press(Message::CancelNovelDarkModeConvert),
                    ]
                    .spacing(10)
                    .align_y(Alignment::Center),
                    bar,
                ]
                .spacing(7),
            )
            .padding([10, 14])
            .width(Length::Fill)
            .style(grouped_card_style(p))
            .into(),
        )
    }

    fn effective_home_pad_x(&self) -> f32 {
        if self.window_width < 820.0 {
            18.0
        } else {
            34.0
        }
    }

    fn effective_home_avail_w(&self) -> f32 {
        let sw = self.effective_home_sidebar_width();
        let px = self.effective_home_pad_x();
        (self.window_width - sw - px * 2.0 - 12.0).max(260.0)
    }

    /// Seamless Panels-style split shell with distinct lighter-gray sidebar contrasting against
    /// pure OLED `#000000` (and optional custom blurred/dimmed background on Home views ONLY).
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
                            background: Some(Background::Color(p.divider)),
                            ..Default::default()
                        }),
                );
        }

        let right_fg: Element<'a, Message> = if let Some(err) = &self.error_banner {
            column![
                container(
                    row![
                        self.txt(format!("Error: {}", err))
                            .size(13)
                            .wrapping(Wrapping::None)
                            .color(Color::from_rgb8(254, 202, 202)),
                        horizontal_space(),
                    ]
                    .padding([7, 18]),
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
        let right_fg: Element<'a, Message> =
            TransitionSlide::new(right_fg, self.view_slide_x, self.view_slide_y).into();

        // Custom right-pane background ONLY in Home views (NEVER in Chapter Grid or Viewer!)
        let right_pane: Element<'a, Message> =
            if self.content_type == ActiveContentType::None {
                if let Some((_, _, bg_handle)) = &self.home_bg_handle {
                    let fit = match self.config.home_bg_fit {
                        HomeBgFitMode::AutoFit => ContentFit::Cover,
                        HomeBgFitMode::Contain => ContentFit::Contain,
                        HomeBgFitMode::Fill => ContentFit::Fill,
                    };
                    let dim = self.config.home_bg_dim.clamp(0.0, 0.95);
                    Stack::new()
                        .push(
                            container(
                                iced_image(bg_handle.clone())
                                    .width(Length::Fill)
                                    .height(Length::Fill)
                                    .content_fit(fit),
                            )
                            .width(Length::Fill)
                            .height(Length::Fill)
                            .style(canvas_backdrop_style(p)),
                        )
                        .push(
                            container(row![])
                                .width(Length::Fill)
                                .height(Length::Fill)
                                .style(move |_| container::Style {
                                    background: Some(Background::Color(Color::from_rgba(
                                        0.0, 0.0, 0.0, dim,
                                    ))),
                                    ..Default::default()
                                }),
                        )
                        .push(
                            container(right_fg)
                                .width(Length::Fill)
                                .height(Length::Fill)
                                .clip(true),
                        )
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .into()
                } else {
                    container(right_fg)
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .clip(true)
                        .style(canvas_backdrop_style(p))
                        .into()
                }
            } else {
                container(right_fg)
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .clip(true)
                    .style(canvas_backdrop_style(p))
                    .into()
            };

        root_row.push(right_pane).into()
    }

    fn view_server_status_dot(&self, p: UiPalette) -> Element<'_, Message> {
        let (dot_col, tip_msg) = if self.manga_server_running {
            (
                Color::from_rgb8(48, 209, 88),
                format!(
                    "LAN Server Running — {} (Click to manage)",
                    self.manga_server_url
                ),
            )
        } else if self.manga_server_error.is_none()
            && (self.config.manga_server_enabled
                || self.config.manga_server_autostart != aether_core::ServerAutoStart::Manual
                || self.manga_server_notice.is_some())
        {
            (
                Color::from_rgb8(255, 159, 10),
                "LAN Server Paused / Stopped Temporarily (Click to start)".to_string(),
            )
        } else {
            (
                Color::from_rgb8(255, 69, 58),
                self.manga_server_error
                    .as_ref()
                    .map(|e| format!("LAN Server Offline — {}", e))
                    .unwrap_or_else(|| "LAN Server Offline / Stopped (Click to enable)".to_string()),
            )
        };
        tip(
            button(
                container(row![])
                    .width(Length::Fixed(10.0))
                    .height(Length::Fixed(10.0))
                    .style(move |_| container::Style {
                        background: Some(Background::Color(dot_col)),
                        border: Border {
                            radius: 5.0.into(),
                            ..Default::default()
                        },
                        ..Default::default()
                    }),
            )
            .padding([9, 9])
            .style(icon_button_style(p))
            .on_press(Message::ToggleSettingsModal),
            tip_msg,
            iced::widget::tooltip::Position::Bottom,
        )
    }

    fn view_home_sidebar(&self, p: UiPalette) -> Element<'_, Message> {
        let is_novels = self.library_section == LibrarySection::Novels;
        let sb_w = self.effective_home_sidebar_width();

        let top_controls = row![
            tip(
                button(icon(IconKind::SidebarMenu, 18.0))
                    .padding([7, 8])
                    .style(icon_button_style(p))
                    .on_press(Message::ToggleHomeSidebar),
                "Collapse Sidebar",
                iced::widget::tooltip::Position::Bottom,
            ),
            horizontal_space(),
            self.view_server_status_dot(p),
            tip(
                button(icon(IconKind::Refresh, 17.0))
                    .padding([7, 8])
                    .style(icon_button_style(p))
                    .on_press(Message::RefreshHomeLibrary),
                "Sync with Find & Reload Library",
                iced::widget::tooltip::Position::Bottom,
            ),
            tip(
                button(icon(IconKind::Settings, 17.0))
                    .padding([7, 8])
                    .style(icon_button_style(p))
                    .on_press(Message::ToggleSettingsModal),
                "Settings, Background & Server (Ctrl+Alt+S)",
                iced::widget::tooltip::Position::Bottom,
            ),
        ]
        .spacing(4)
        .align_y(Alignment::Center);

        // Manga / Novels segmented switcher
        let sec_btn = |sec: LibrarySection, ico: IconKind, label: &'static str| {
            let active = self.library_section == sec;
            button(
                row![
                    icon(ico, 15.0),
                    self.txt_semi(label)
                        .size(14)
                        .color(if active { p.text_primary } else { p.text_muted }),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .padding([8, 8])
            .style(menu_row_style(p, active))
            .on_press(Message::SetLibrarySection(sec))
        };

        let section_switcher = container(
            row![
                sec_btn(LibrarySection::Manga, IconKind::Book, "Manga"),
                sec_btn(LibrarySection::Novels, IconKind::Novel, "Novels"),
            ]
            .spacing(4),
        )
        .width(Length::Fill)
        .padding(4)
        .style(grouped_card_style(p));

        let is_reading_now =
            self.content_type == ActiveContentType::None && self.home_tab == HomeTab::ReadingNow;
        let is_favorites =
            self.content_type == ActiveContentType::None && self.home_tab == HomeTab::Favorites;
        let is_search =
            self.content_type == ActiveContentType::None && self.home_tab == HomeTab::Search;
        let is_all = self.content_type == ActiveContentType::None
            && self.home_tab == HomeTab::AllManga
            && self.home_selected_root.is_none();
        let is_history =
            self.content_type == ActiveContentType::None && self.home_tab == HomeTab::History;

        let menu_row = |ico: IconKind, label: &'static str, active: bool, msg: Message| {
            let txt: Element<'_, Message> = if active {
                self.txt_semi(label).size(16).color(p.text_primary).into()
            } else {
                self.txt(label).size(16).color(p.text_primary).into()
            };
            button(
                row![icon(ico, 17.0), txt, horizontal_space()]
                    .spacing(12)
                    .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .padding([11, 14])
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
                    if is_novels { "All Novels" } else { "All Manga" },
                    is_all,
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

        // Collapsible Pinned section
        let pinned_works = self.tracker.pinned_folders_sorted();
        let pinned_header = button(
            row![
                self.txt_semi("Pinned").size(16).color(p.text_primary),
                horizontal_space(),
                icon(
                    if self.home_pinned_expanded {
                        IconKind::ChevronDown
                    } else {
                        IconKind::ChevronRight
                    },
                    14.0,
                ),
            ]
            .align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .padding([5, 6])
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
                                icon(IconKind::PinFilled, 14.0),
                                self.txt(Self::truncate_home_title(&pf.display_name, 18))
                                    .size(15)
                                    .color(p.text_primary)
                                    .wrapping(Wrapping::None),
                                horizontal_space(),
                            ]
                            .spacing(10)
                            .align_y(Alignment::Center),
                        )
                        .width(Length::Fill)
                        .padding([9, 12])
                        .style(menu_row_style(p, is_open))
                        .on_press(Message::OpenTrackedSeries {
                            folder_path: path.clone(),
                            resume_directly: false,
                        }),
                        tip(
                            button(icon(IconKind::Close, 12.0))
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

        // Collapsible Folders / Libraries section
        let lib_header = button(
            row![
                self.txt_semi(if is_novels { "Novel Folders" } else { "Folders" })
                    .size(16)
                    .color(p.text_primary),
                horizontal_space(),
                icon(
                    if self.home_libraries_expanded {
                        IconKind::ChevronDown
                    } else {
                        IconKind::ChevronRight
                    },
                    14.0,
                ),
            ]
            .align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .padding([5, 6])
        .style(icon_button_style(p))
        .on_press(Message::ToggleHomeLibrariesExpanded);

        let mut lib_section = Column::new().spacing(6).push(lib_header);
        if self.home_libraries_expanded {
            let section_roots = self.active_section_roots();
            let mut col = Column::new().spacing(1);
            for (idx, root_path) in section_roots.iter().enumerate() {
                if idx > 0 {
                    col = col.push(self.sidebar_row_divider(p));
                }
                let name = root_path
                    .file_name()
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or_else(|| root_path.to_string_lossy().to_string());
                let is_find = !is_novels && self.find_manga_roots.contains(root_path);
                let is_local = if is_novels {
                    self.config.novel_root_folders.iter().any(|r| r == root_path)
                } else {
                    self.config.manga_root_folders.iter().any(|r| r == root_path)
                };
                let is_selected_root = self.content_type == ActiveContentType::None
                    && self.home_tab == HomeTab::AllManga
                    && self.home_selected_root.as_ref() == Some(root_path);

                let mut item_row = row![
                    button(
                        row![
                            icon(IconKind::OpenFolder, 15.0),
                            self.txt(Self::truncate_home_title(&name, 14))
                                .size(15)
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
                    .padding([9, 12])
                    .style(menu_row_style(p, is_selected_root))
                    .on_press(Message::SelectMangaRoot(Some(root_path.clone()))),
                ]
                .spacing(2)
                .align_y(Alignment::Center);

                if is_local && !is_find {
                    let rm_msg = if is_novels {
                        Message::RemoveNovelRootFolder(root_path.clone())
                    } else {
                        Message::RemoveMangaRootFolder(root_path.clone())
                    };
                    item_row = item_row.push(tip(
                        button(icon(IconKind::Close, 12.0))
                            .padding([6, 6])
                            .style(icon_button_style(p))
                            .on_press(rm_msg),
                        "Remove Folder",
                        iced::widget::tooltip::Position::Right,
                    ));
                }
                col = col.push(item_row);
            }

            if !section_roots.is_empty() {
                col = col.push(self.sidebar_row_divider(p));
            }
            col = col.push(
                button(
                    row![
                        icon(IconKind::PlusFolder, 16.0),
                self.txt_med(if is_novels {
                    "Add Novel"
                } else {
                    "Add Manga"
                })
                .size(16)
                .color(p.accent),
                horizontal_space(),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .padding([11, 13])
        .style(menu_row_style(p, false))
        .on_press(if is_novels {
            Message::AddNovelWork
        } else {
            Message::AddMangaWork
        }),
            );

            lib_section = lib_section.push(
                container(col)
                    .width(Length::Fill)
                    .padding(4)
                    .style(grouped_card_style(p)),
            );
        }

        // Bottom quick-open card
        let quick_open = container(
            column![
                button(
                    row![
                        icon(IconKind::OpenFile, 16.0),
                        self.txt("Open File")
                            .size(15)
                            .color(p.text_primary)
                            .wrapping(Wrapping::None),
                        horizontal_space(),
                    ]
                    .spacing(10)
                    .align_y(Alignment::Center),
                )
                .width(Length::Fill)
                .padding([10, 14])
                .style(menu_row_style(p, false))
                .on_press(Message::RequestOpenFiles),
                self.sidebar_row_divider(p),
                button(
                    row![
                        icon(IconKind::OpenFolder, 16.0),
                        self.txt("Open Folder")
                            .size(15)
                            .color(p.text_primary)
                            .wrapping(Wrapping::None),
                        horizontal_space(),
                    ]
                    .spacing(10)
                    .align_y(Alignment::Center),
                )
                .width(Length::Fill)
                .padding([10, 14])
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
                    self.txt_bold("Menu").size(34).color(p.text_primary),
                    horizontal_space(),
                ]
                .padding([0, 4]),
            )
            .push(section_switcher)
            .push(menu_group)
            .push(pinned_section)
            .push(lib_section);

        let is_archive =
            self.content_type == ActiveContentType::None && self.home_tab == HomeTab::Archive;
        let archive_count = self.home_archived_catalog.len() + self.mummified_store.chapters.len();
        sidebar_inner = sidebar_inner.push(
            container(
                button(
                    row![
                        icon(IconKind::Library, 16.0),
                        self.txt_med("Archive")
                            .size(15)
                            .color(p.text_primary),
                        horizontal_space(),
                        self.txt(format!("{}", archive_count))
                            .size(13)
                            .color(p.text_muted),
                    ]
                    .spacing(10)
                    .align_y(Alignment::Center),
                )
                .width(Length::Fill)
                .padding([10, 12])
                .style(menu_row_style(p, is_archive))
                .on_press(Message::SetHomeTab(HomeTab::Archive)),
            )
            .width(Length::Fill)
            .padding(4)
            .style(grouped_card_style(p)),
        );

        if self.anonymous_mode {
            sidebar_inner = sidebar_inner.push(
                container(
                    self.txt("Anonymous Mode")
                        .size(13)
                        .color(Color::from_rgb8(255, 214, 10)),
                )
                .width(Length::Fill)
                .padding([10, 12])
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
        .width(Length::Fixed(sb_w))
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
        let pad_x = self.effective_home_pad_x() as u16;
        let top_bar_strip: Element<'_, Message> = if self.home_sidebar_collapsed {
            row![
                tip(
                    button(icon(IconKind::SidebarMenu, 18.0))
                        .padding([7, 9])
                        .style(icon_button_style(p))
                        .on_press(Message::ToggleHomeSidebar),
                    "Show Sidebar",
                    iced::widget::tooltip::Position::Bottom,
                ),
                horizontal_space(),
                self.view_server_status_dot(p),
                tip(
                    button(icon(IconKind::Refresh, 17.0))
                        .padding([7, 9])
                        .style(icon_button_style(p))
                        .on_press(Message::RefreshHomeLibrary),
                    "Sync with Find",
                    iced::widget::tooltip::Position::Bottom,
                ),
                tip(
                    button(icon(IconKind::Settings, 17.0))
                        .padding([7, 9])
                        .style(icon_button_style(p))
                        .on_press(Message::ToggleSettingsModal),
                    "Settings (Ctrl+Alt+S)",
                    iced::widget::tooltip::Position::Bottom,
                ),
            ]
            .spacing(6)
            .align_y(Alignment::Center)
            .padding([12, pad_x])
            .into()
        } else {
            container(vertical_space())
                .height(Length::Fixed(24.0))
                .into()
        };

        let body: Element<'_, Message> = match self.home_tab {
            HomeTab::ReadingNow => self.view_home_reading_now(p),
            HomeTab::Favorites => self.view_home_favorites(p),
            HomeTab::Search => self.view_home_search(p),
            HomeTab::AllManga => self.view_home_all_manga(p),
            HomeTab::History => self.view_home_history(p),
            HomeTab::Archive => self.view_home_archive(p),
        };

        let mut main_col = column![top_bar_strip].width(Length::Fill).height(Length::Fill);
        if let Some(job_banner) = self.view_dark_mode_job_banner(p) {
            main_col = main_col.push(
                container(job_banner)
                    .padding([0, pad_x])
                    .width(Length::Fill),
            );
        }
        main_col.push(body).into()
    }

    fn fixed_cover_placeholder(
        &self,
        p: UiPalette,
        ico: IconKind,
        w: f32,
        h: f32,
        r: f32,
    ) -> Element<'_, Message> {
        container(icon(ico, (w * 0.28).clamp(18.0, 40.0)))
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
        let is_novels = self.library_section == LibrarySection::Novels;
        let now_secs = aether_core::tracking::current_unix_secs();
        let roots = self.active_section_roots();
        let works = self.active_section_works();
        let resume_items: Vec<_> = if roots.is_empty() && works.is_empty() {
            Vec::new()
        } else {
            self.tracker
                .in_progress_resume_items_in_scope(&roots, &works)
                .into_iter()
                .filter(|it| !self.is_folder_archived(Path::new(&it.folder_path)))
                .collect()
        };

        let pad_x = self.effective_home_pad_x() as u16;
        let avail_w = self.effective_home_avail_w();
        let card_gap: f32 = 22.0;
        let h_cols = ((avail_w + card_gap) / 420.0).floor().max(1.0) as usize;
        let h_card_w = ((avail_w - card_gap * (h_cols.saturating_sub(1) as f32)) / h_cols as f32)
            .clamp(280.0, 470.0)
            .min(avail_w);

        let mut content = Column::new()
            .spacing(36)
            .padding([0, pad_x])
            .width(Length::Fill);

        content = content.push(self.txt_bold("Reading Now").size(42).color(p.text_primary));

        // 1. Pick Up Where You Left Off
        if !resume_items.is_empty() {
            let mut rows = Column::new().spacing(18);
            for chunk in resume_items.chunks(h_cols) {
                let mut r = Row::new().spacing(card_gap);
                for item in chunk {
                    let cover = self.home_chapter_covers.get(&item.chapter_path);
                    let when = aether_core::tracking::format_relative_with_device(
                        item.updated_at,
                        now_secs,
                        item.device.as_deref(),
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
                            .width(Length::Fixed(110.0))
                            .height(Length::Fixed(158.0))
                            .content_fit(ContentFit::Fill)
                            .into()
                    } else {
                        self.fixed_cover_placeholder(
                            p,
                            if is_novels {
                                IconKind::Novel
                            } else {
                                IconKind::Book
                            },
                            110.0,
                            158.0,
                            12.0,
                        )
                    };

                    let fill_p = (ratio * 1000.0).round() as u16;
                    let rest_p = 1000u16.saturating_sub(fill_p);
                    let prog_bar = container(
                        row![
                            container(horizontal_space())
                                .width(Length::FillPortion(
                                    fill_p.max(if ratio > 0.0 { 1 } else { 0 })
                                ))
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
                        background: Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.14))),
                        border: Border {
                            radius: 2.0.into(),
                            ..Default::default()
                        },
                        ..Default::default()
                    });

                    let hover_bg = if p.is_light {
                        Color::from_rgba(0.0, 0.0, 0.0, 0.055)
                    } else {
                        Color::from_rgba(1.0, 1.0, 1.0, 0.068)
                    };

                    let more_btn = tip(
                        button(icon(IconKind::MoreHorizontal, 18.0))
                            .padding([8, 8])
                            .style(card_more_button_style(p))
                            .on_press(Message::OpenHomeChapterContextMenu {
                                folder_path: PathBuf::from(&item.folder_path),
                                chapter_path: item.chapter_path.clone(),
                                title: item.chapter_title.clone(),
                                completed: false,
                            }),
                        "Actions",
                        iced::widget::tooltip::Position::Top,
                    );

                    r = r.push(
                        HoverCard::new(
                            container(
                                row![
                                    button(
                                        row![
                                            thumb,
                                            column![
                                                self.txt_bold(Self::truncate_home_title(
                                                    &item.chapter_title,
                                                    20
                                                ))
                                                .size(17)
                                                .color(p.text_primary)
                                                .wrapping(Wrapping::None),
                                                self.txt(Self::truncate_home_title(
                                                    &item.folder_name,
                                                    22
                                                ))
                                                .size(15)
                                                .color(p.text_muted)
                                                .wrapping(Wrapping::None),
                                                self.txt(when).size(13).color(p.text_muted),
                                                self.txt_med(pct_label).size(14).color(p.accent),
                                                prog_bar,
                                            ]
                                            .spacing(5)
                                            .width(Length::Fill)
                                            .align_x(Alignment::Start),
                                        ]
                                        .spacing(16)
                                        .align_y(Alignment::Center),
                                    )
                                    .width(Length::Fill)
                                    .padding(0)
                                    .style(transparent_button_style(p))
                                    .on_press(Message::OpenChapterDirect {
                                        folder_path: PathBuf::from(&item.folder_path),
                                        chapter_path: item.chapter_path.clone(),
                                    }),
                                    more_btn,
                                ]
                                .spacing(6)
                                .align_y(Alignment::Center),
                            )
                            .padding(8)
                            .width(Length::Fixed(h_card_w)),
                            hover_bg,
                            14.0,
                        ),
                    );
                }
                rows = rows.push(r);
            }

            content = content.push(
                column![
                    self.txt_bold("Pick Up Where You Left Off")
                        .size(25)
                        .color(p.text_primary),
                    rows,
                ]
                .spacing(16),
            );
        }

        // 2. Dynamic Next Up
        if !self.home_next_up.is_empty() {
            let mut rows = Column::new().spacing(18);
            for chunk in self.home_next_up.chunks(h_cols) {
                let mut r = Row::new().spacing(card_gap);
                for item in chunk {
                    let cover = self.home_chapter_covers.get(&item.chapter_path);
                    let thumb: Element<'_, Message> = if let Some((_, _, handle)) = cover {
                        iced_image(handle.clone())
                            .width(Length::Fixed(96.0))
                            .height(Length::Fixed(138.0))
                            .content_fit(ContentFit::Fill)
                            .into()
                    } else {
                        self.fixed_cover_placeholder(p, IconKind::Play, 96.0, 138.0, 11.0)
                    };

                    let hover_bg = if p.is_light {
                        Color::from_rgba(0.0, 0.0, 0.0, 0.055)
                    } else {
                        Color::from_rgba(1.0, 1.0, 1.0, 0.068)
                    };

                    let more_btn = tip(
                        button(icon(IconKind::MoreHorizontal, 18.0))
                            .padding([8, 8])
                            .style(card_more_button_style(p))
                            .on_press(Message::OpenHomeChapterContextMenu {
                                folder_path: item.folder_path.clone(),
                                chapter_path: item.chapter_path.clone(),
                                title: item.chapter_title.clone(),
                                completed: false,
                            }),
                        "Actions",
                        iced::widget::tooltip::Position::Top,
                    );

                    r = r.push(
                        HoverCard::new(
                            container(
                                row![
                                    button(
                                        row![
                                            thumb,
                                            column![
                                                self.txt_bold(Self::truncate_home_title(
                                                    &item.chapter_title,
                                                    20
                                                ))
                                                .size(17)
                                                .color(p.text_primary)
                                                .wrapping(Wrapping::None),
                                                self.txt(Self::truncate_home_title(
                                                    &item.folder_name,
                                                    22
                                                ))
                                                .size(15)
                                                .color(p.text_muted)
                                                .wrapping(Wrapping::None),
                                                self.txt(format!(
                                                    "After {}",
                                                    Self::truncate_home_title(
                                                        &item.last_finished_title,
                                                        18
                                                    )
                                                ))
                                                .size(13)
                                                .color(p.text_muted)
                                                .wrapping(Wrapping::None),
                                                self.txt_med(if is_novels {
                                                    "Next Volume"
                                                } else {
                                                    "Next Chapter"
                                                })
                                                .size(14)
                                                .color(p.accent),
                                            ]
                                            .spacing(5)
                                            .width(Length::Fill)
                                            .align_x(Alignment::Start),
                                        ]
                                        .spacing(16)
                                        .align_y(Alignment::Center),
                                    )
                                    .width(Length::Fill)
                                    .padding(0)
                                    .style(transparent_button_style(p))
                                    .on_press(Message::OpenChapterDirect {
                                        folder_path: item.folder_path.clone(),
                                        chapter_path: item.chapter_path.clone(),
                                    }),
                                    more_btn,
                                ]
                                .spacing(6)
                                .align_y(Alignment::Center),
                            )
                            .padding(8)
                            .width(Length::Fixed(h_card_w)),
                            hover_bg,
                            14.0,
                        ),
                    );
                }
                rows = rows.push(r);
            }

            content = content.push(
                column![
                    self.txt_bold("Next Up").size(25).color(p.text_primary),
                    rows,
                ]
                .spacing(16),
            );
        }

        // 3. New Chapters / New Books
        if !self.home_new_chapters.is_empty() {
            let mut rows = Column::new().spacing(18);
            for chunk in self.home_new_chapters.chunks(h_cols) {
                let mut r = Row::new().spacing(card_gap);
                for nb in chunk {
                    let cover = self.home_chapter_covers.get(&nb.latest_chapter_path);
                    let when = aether_core::tracking::format_relative_timestamp(
                        nb.newest_ts,
                        now_secs,
                    );
                    let thumb: Element<'_, Message> = if let Some((_, _, handle)) = cover {
                        iced_image(handle.clone())
                            .width(Length::Fixed(110.0))
                            .height(Length::Fixed(158.0))
                            .content_fit(ContentFit::Fill)
                            .into()
                    } else {
                        self.fixed_cover_placeholder(
                            p,
                            if is_novels {
                                IconKind::Novel
                            } else {
                                IconKind::Book
                            },
                            110.0,
                            158.0,
                            12.0,
                        )
                    };

                    let hover_bg = if p.is_light {
                        Color::from_rgba(0.0, 0.0, 0.0, 0.055)
                    } else {
                        Color::from_rgba(1.0, 1.0, 1.0, 0.068)
                    };

                    let more_btn = tip(
                        button(icon(IconKind::MoreHorizontal, 18.0))
                            .padding([8, 8])
                            .style(card_more_button_style(p))
                            .on_press(Message::OpenSeriesContextMenu {
                                folder_path: nb.folder_path.clone(),
                            }),
                        "Actions",
                        iced::widget::tooltip::Position::Top,
                    );

                    r = r.push(
                        HoverCard::new(
                            container(
                                row![
                                    button(
                                        row![
                                            thumb,
                                            column![
                                                container(
                                                    self.txt_bold(&nb.badge)
                                                        .size(11)
                                                        .color(p.accent_text),
                                                )
                                                .padding([3, 8])
                                                .style(move |_| container::Style {
                                                    background: Some(Background::Color(p.accent)),
                                                    border: Border {
                                                        radius: 6.0.into(),
                                                        ..Default::default()
                                                    },
                                                    ..Default::default()
                                                }),
                                                self.txt_bold(Self::truncate_home_title(
                                                    &nb.headline,
                                                    20
                                                ))
                                                .size(17)
                                                .color(p.text_primary)
                                                .wrapping(Wrapping::None),
                                                self.txt(Self::truncate_home_title(
                                                    &nb.folder_name,
                                                    22
                                                ))
                                                .size(15)
                                                .color(p.text_muted)
                                                .wrapping(Wrapping::None),
                                                self.txt(when).size(13).color(p.text_muted),
                                            ]
                                            .spacing(5)
                                            .width(Length::Fill)
                                            .align_x(Alignment::Start),
                                        ]
                                        .spacing(16)
                                        .align_y(Alignment::Center),
                                    )
                                    .width(Length::Fill)
                                    .padding(0)
                                    .style(transparent_button_style(p))
                                    .on_press(Message::OpenTrackedSeries {
                                        folder_path: nb.folder_path.clone(),
                                        resume_directly: false,
                                    }),
                                    more_btn,
                                ]
                                .spacing(6)
                                .align_y(Alignment::Center),
                            )
                            .padding(8)
                            .width(Length::Fixed(h_card_w)),
                            hover_bg,
                            14.0,
                        ),
                    );
                }
                rows = rows.push(r);
            }

            content = content.push(
                column![
                    row![
                        self.txt_bold(if is_novels {
                            "New Books"
                        } else {
                            "New Chapters"
                        })
                        .size(25)
                        .color(p.text_primary),
                        horizontal_space(),
                        self.txt_med("Last 7 days").size(14).color(p.accent),
                    ]
                    .align_y(Alignment::Center),
                    rows,
                ]
                .spacing(16),
            );
        }

        // 4. Your Manga / Your Novels (5-column responsive grid)
        if !self.home_catalog.is_empty() {
            content = content.push(
                column![
                    row![
                        self.txt_bold(if is_novels {
                            "Your Novels"
                        } else {
                            "Your Manga"
                        })
                        .size(25)
                        .color(p.text_primary),
                        horizontal_space(),
                        button(self.txt_med("See All").size(15).color(p.accent))
                            .padding([4, 8])
                            .style(icon_button_style(p))
                            .on_press(Message::SelectMangaRoot(None)),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                    self.view_manga_poster_grid(p, &self.home_catalog, avail_w),
                ]
                .spacing(18),
            );
        } else if resume_items.is_empty() {
            content = content.push(self.view_empty_library_cta(p));
        }

        content = content.push(vertical_space().height(Length::Fixed(34.0)));

        scrollable(content)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }

    fn view_home_favorites(&self, p: UiPalette) -> Element<'_, Message> {
        let is_novels = self.library_section == LibrarySection::Novels;
        let pad_x = self.effective_home_pad_x() as u16;
        let avail_w = self.effective_home_avail_w();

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
                fp.is_file() && crate::app::library::library_item_kind_for_path(fp).is_some()
            })
            .collect();

        let mut content = Column::new()
            .spacing(28)
            .padding([0, pad_x])
            .width(Length::Fill);

        content = content.push(self.txt_bold("Favorites").size(38).color(p.text_primary));

        if fav_works.is_empty() && fav_chapters.is_empty() {
            content = content.push(
                container(
                    column![
                        icon(IconKind::StarOutline, 36.0),
                        self.txt_semi("No favorites yet")
                            .size(18)
                            .color(p.text_primary),
                        self.txt("Tap ⋯ on any series or chapter and choose Add to Favorites.")
                            .size(14)
                            .color(p.text_muted),
                    ]
                    .spacing(10)
                    .align_x(Alignment::Center),
                )
                .width(Length::Fill)
                .padding([52, 24])
                .align_x(Horizontal::Center)
                .style(grouped_card_style(p)),
            );
        }

        if !fav_works.is_empty() {
            content = content.push(
                column![
                    self.txt_bold(if is_novels { "Novels" } else { "Series" })
                        .size(25)
                        .color(p.text_primary),
                    self.view_manga_poster_grid(p, &fav_works, avail_w),
                ]
                .spacing(16),
            );
        }

        if !fav_chapters.is_empty() {
            let mut ch_col = Column::new().spacing(10);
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
                        .width(Length::Fixed(62.0))
                        .height(Length::Fixed(88.0))
                        .content_fit(ContentFit::Fill)
                        .into()
                } else {
                    self.fixed_cover_placeholder(p, IconKind::Book, 62.0, 88.0, 9.0)
                };
                let folder = fp.parent().map(PathBuf::from).unwrap_or_default();
                let hover_bg = if p.is_light {
                    Color::from_rgba(0.0, 0.0, 0.0, 0.055)
                } else {
                    Color::from_rgba(1.0, 1.0, 1.0, 0.068)
                };
                ch_col = ch_col.push(HoverCard::new(
                    container(
                        row![
                            button(
                                row![
                                    thumb,
                                    column![
                                        self.txt_bold(Self::truncate_home_title(&title, 42))
                                            .size(16)
                                            .color(p.text_primary)
                                            .wrapping(Wrapping::None),
                                        self.txt(format!("{} · {}", series_name, badge))
                                            .size(14)
                                            .color(p.text_muted)
                                            .wrapping(Wrapping::None),
                                    ]
                                    .spacing(4)
                                    .width(Length::Fill),
                                ]
                                .spacing(16)
                                .align_y(Alignment::Center),
                            )
                            .width(Length::Fill)
                            .padding(0)
                            .style(transparent_button_style(p))
                            .on_press(Message::OpenChapterDirect {
                                folder_path: folder.clone(),
                                chapter_path: fp.clone(),
                            }),
                            button(icon(IconKind::MoreHorizontal, 18.0))
                                .padding([8, 10])
                                .style(card_more_button_style(p))
                                .on_press(Message::OpenHomeChapterContextMenu {
                                    folder_path: folder,
                                    chapter_path: fp.clone(),
                                    title,
                                    completed: false,
                                }),
                        ]
                        .spacing(8)
                        .align_y(Alignment::Center),
                    )
                    .padding(8)
                    .width(Length::Fill),
                    hover_bg,
                    12.0,
                ));
            }
            content = content.push(
                column![
                    self.txt_bold(if is_novels { "Volumes" } else { "Chapters" })
                        .size(25)
                        .color(p.text_primary),
                    ch_col,
                ]
                .spacing(14),
            );
        }

        content = content.push(vertical_space().height(Length::Fixed(34.0)));

        scrollable(content)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }

    fn view_home_search(&self, p: UiPalette) -> Element<'_, Message> {
        let is_novels = self.library_section == LibrarySection::Novels;
        let pad_x = self.effective_home_pad_x() as u16;
        let avail_w = self.effective_home_avail_w();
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

        let content = column![
            self.txt_bold("Search").size(38).color(p.text_primary),
            text_input(
                if is_novels {
                    "Search novels..."
                } else {
                    "Search manga series..."
                },
                &self.home_search_query
            )
            .on_input(Message::HomeSearchChanged)
            .padding([12, 16])
            .size(15)
            .style(move |_, _| text_input::Style {
                background: Background::Color(p.bg_card),
                border: Border {
                    color: Color::TRANSPARENT,
                    width: 0.0,
                    radius: 12.0.into(),
                },
                icon: p.text_muted,
                placeholder: p.text_muted,
                value: p.text_primary,
                selection: p.bg_selected,
            })
            .width(Length::Fixed((avail_w * 0.6).clamp(240.0, 560.0))),
            if filtered.is_empty() {
                Element::from(
                    self.txt(if is_novels {
                        "No matching novels found."
                    } else {
                        "No matching manga found."
                    })
                    .size(15)
                    .color(p.text_muted),
                )
            } else {
                self.view_manga_poster_grid(p, &filtered, avail_w)
            },
        ]
        .spacing(24)
        .padding([0, pad_x])
        .width(Length::Fill);

        scrollable(content)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }

    fn view_home_all_manga(&self, p: UiPalette) -> Element<'_, Message> {
        let is_novels = self.library_section == LibrarySection::Novels;
        let pad_x = self.effective_home_pad_x() as u16;
        let avail_w = self.effective_home_avail_w();
        let heading = self
            .home_selected_root
            .as_ref()
            .and_then(|r| r.file_name())
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| {
                if is_novels {
                    "All Novels".into()
                } else {
                    "All Manga".into()
                }
            });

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

        let filter_pill = |mode: HomeCatalogFilter, label: &'static str| {
            button(self.txt_med(label).size(14))
                .padding([7, 15])
                .style(pill_toggle_style(p, self.home_catalog_filter == mode))
                .on_press(Message::SetHomeCatalogFilter(mode))
        };

        let mut content = column![
            row![
                self.txt_bold(heading).size(38).color(p.text_primary),
                self.txt(format!("{}", filtered.len()))
                    .size(18)
                    .color(p.text_muted),
                horizontal_space(),
                button(
                    row![
                        icon(IconKind::PlusFolder, 16.0),
                        self.txt_med(if is_novels { "Add Novel" } else { "Add Manga" })
                            .size(15)
                            .color(p.accent),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                )
                .padding([10, 16])
                .style(pill_button_style(p))
                .on_press(if is_novels {
                    Message::AddNovelWork
                } else {
                    Message::AddMangaWork
                }),
            ]
            .spacing(12)
            .align_y(Alignment::Center),
            row![
                filter_pill(HomeCatalogFilter::All, "All"),
                filter_pill(HomeCatalogFilter::Pinned, "Pinned"),
                filter_pill(HomeCatalogFilter::InProgress, "In Progress"),
                filter_pill(HomeCatalogFilter::Unread, "Unread"),
            ]
            .spacing(10),
        ]
        .spacing(24)
        .padding([0, pad_x])
        .width(Length::Fill);

        if filtered.is_empty() {
            content = content.push(self.view_empty_library_cta(p));
        } else {
            content = content.push(self.view_manga_poster_grid(p, &filtered, avail_w));
        }

        content = content.push(vertical_space().height(Length::Fixed(34.0)));

        scrollable(content)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }

    fn view_home_archive(&self, p: UiPalette) -> Element<'_, Message> {
        let pad_x = self.effective_home_pad_x() as u16;
        let avail_w = self.effective_home_avail_w();
        let series_cnt = self.home_archived_catalog.len();
        let mum_cnt = self.mummified_store.chapters.len();

        let mut content = Column::new()
            .spacing(22)
            .padding([0, pad_x])
            .width(Length::Fill);

        content = content.push(
            row![
                self.txt_bold("Archive").size(42).color(p.text_primary),
                horizontal_space(),
            ]
            .spacing(12)
            .align_y(Alignment::Center),
        );

        let sub_tabs = row![
            button(self.txt_med(format!("Archived Series ({series_cnt})")).size(14))
                .padding([8, 16])
                .style(pill_toggle_style(
                    p,
                    self.archive_sub_tab == ArchiveSubTab::Series,
                ))
                .on_press(Message::SetArchiveSubTab(ArchiveSubTab::Series)),
            button(self.txt_med(format!("Mummified ({mum_cnt})")).size(14))
                .padding([8, 16])
                .style(pill_toggle_style(
                    p,
                    self.archive_sub_tab == ArchiveSubTab::Mummified,
                ))
                .on_press(Message::SetArchiveSubTab(ArchiveSubTab::Mummified)),
        ]
        .spacing(10)
        .align_y(Alignment::Center);
        content = content.push(sub_tabs);

        match self.archive_sub_tab {
            ArchiveSubTab::Series => {
                if self.home_archived_catalog.is_empty() {
                    content = content.push(
                        container(
                            column![
                                icon(IconKind::Library, 36.0),
                                self.txt_semi("Archive is empty")
                                    .size(18)
                                    .color(p.text_primary),
                                self.txt("Use ⋯ → Archive Series on any work to move it here without deleting progress.")
                                    .size(14)
                                    .color(p.text_muted),
                            ]
                            .spacing(10)
                            .align_x(Alignment::Center),
                        )
                        .width(Length::Fill)
                        .padding([52, 24])
                        .align_x(Horizontal::Center)
                        .style(grouped_card_style(p)),
                    );
                } else {
                    content = content.push(self.view_manga_poster_grid(
                        p,
                        &self.home_archived_catalog,
                        avail_w,
                    ));
                }
            }
            ArchiveSubTab::Mummified => {
                if self.mummified_store.chapters.is_empty() {
                    content = content.push(
                        container(
                            column![
                                icon(IconKind::Book, 36.0),
                                self.txt_semi("No mummified chapters yet")
                                    .size(18)
                                    .color(p.text_primary),
                                self.txt("Click Mummify while reading any chapter to save an independent copy outside its folder so it survives deletion.")
                                    .size(14)
                                    .color(p.text_muted),
                            ]
                            .spacing(10)
                            .align_x(Alignment::Center),
                        )
                        .width(Length::Fill)
                        .padding([52, 24])
                        .align_x(Horizontal::Center)
                        .style(grouped_card_style(p)),
                    );
                } else {
                    let mut list_col = Column::new().spacing(10);
                    for ch in &self.mummified_store.chapters {
                        let cover = self.mummified_covers.get(&ch.id);
                        let thumb: Element<'_, Message> = if let Some((_, _, handle)) = cover {
                            iced_image(handle.clone())
                                .width(Length::Fixed(64.0))
                                .height(Length::Fixed(92.0))
                                .content_fit(ContentFit::Fill)
                                .into()
                        } else {
                            self.fixed_cover_placeholder(p, IconKind::Book, 64.0, 92.0, 9.0)
                        };
                        let sz_mb = ch.size_bytes as f64 / (1024.0 * 1024.0);
                        let sz_txt = if sz_mb >= 1.0 {
                            format!("{:.1} MB", sz_mb)
                        } else {
                            format!("{:.0} KB", ch.size_bytes as f64 / 1024.0)
                        };
                        let date_short = ch
                            .mummified_at_iso
                            .get(..10)
                            .unwrap_or(ch.mummified_at_iso.as_str());
                        let meta_line = format!(
                            "{} · {} · {} pages · {}",
                            ch.format.to_uppercase(),
                            sz_txt,
                            ch.page_count,
                            date_short
                        );
                        let stored_path = PathBuf::from(&ch.stored_path);
                        let open_btn = button(
                            row![
                                thumb,
                                column![
                                    self.txt_bold(Self::truncate_home_title(&ch.chapter_title, 44))
                                        .size(17)
                                        .color(p.text_primary)
                                        .wrapping(Wrapping::None),
                                    self.txt(Self::truncate_home_title(&ch.series_name, 42))
                                        .size(14)
                                        .color(p.text_muted)
                                        .wrapping(Wrapping::None),
                                    self.txt(meta_line).size(12).color(p.text_muted),
                                ]
                                .spacing(4)
                                .width(Length::Fill),
                            ]
                            .spacing(16)
                            .align_y(Alignment::Center),
                        )
                        .width(Length::Fill)
                        .padding(0)
                        .style(transparent_button_style(p))
                        .on_press(Message::OpenMummifiedChapter(ch.id.clone()));

                        let actions = row![
                            tip(
                                button(icon(IconKind::OpenFolder, 15.0))
                                    .padding([7, 9])
                                    .style(icon_button_style(p))
                                    .on_press(Message::ContextOpenInFileManager(stored_path)),
                                "Open Stored Folder",
                                iced::widget::tooltip::Position::Top,
                            ),
                            tip(
                                button(icon(IconKind::Trash, 15.0))
                                    .padding([7, 9])
                                    .style(icon_button_style(p))
                                    .on_press(Message::DeleteMummifiedChapter(ch.id.clone())),
                                "Delete Mummified Copy",
                                iced::widget::tooltip::Position::Top,
                            ),
                        ]
                        .spacing(4)
                        .align_y(Alignment::Center);

                        list_col = list_col.push(
                            container(
                                row![open_btn, actions]
                                    .spacing(10)
                                    .align_y(Alignment::Center),
                            )
                            .padding(10)
                            .width(Length::Fill)
                            .style(grouped_card_style(p)),
                        );
                    }
                    content = content.push(list_col);
                }
            }
        }

        content = content.push(vertical_space().height(Length::Fixed(34.0)));
        scrollable(content)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }

    fn view_home_history(&self, p: UiPalette) -> Element<'_, Message> {
        const PER_PAGE: usize = 50;
        let now_secs = aether_core::tracking::current_unix_secs();
        let pad_x = self.effective_home_pad_x() as u16;
        let avail_w = self.effective_home_avail_w();
        let items = self.filtered_history_entries();
        let total = items.len();
        let total_pages = (total.saturating_add(PER_PAGE - 1) / PER_PAGE).max(1);
        let page = self.history_page.min(total_pages - 1);
        let start = page * PER_PAGE;
        let end = (start + PER_PAGE).min(total);
        let slice = &items[start..end];

        let (works_list, vols_list) = self.history_filter_options();
        let mut work_opts = vec!["All Works".to_string()];
        work_opts.extend(works_list);
        let selected_work = self
            .history_filter_work
            .clone()
            .unwrap_or_else(|| "All Works".to_string());

        let mut vol_opts = vec!["All Volumes".to_string()];
        for v in &vols_list {
            vol_opts.push(format!("Vol {v}"));
        }
        let selected_vol = self
            .history_filter_volume
            .as_ref()
            .map(|v| format!("Vol {v}"))
            .unwrap_or_else(|| "All Volumes".to_string());

        let has_filters = !self.history_search_query.trim().is_empty()
            || self.history_filter_work.is_some()
            || self.history_filter_volume.is_some()
            || !self.history_filter_number.trim().is_empty();

        let mut content = Column::new()
            .spacing(18)
            .padding([0, pad_x])
            .width(Length::Fill);

        let mut head_row = row![
            self.txt_bold("History").size(38).color(p.text_primary),
            self.txt(format!("{}", total))
                .size(18)
                .color(p.text_muted),
            horizontal_space(),
        ]
        .spacing(12)
        .align_y(Alignment::Center);

        if has_filters {
            head_row = head_row.push(
                button(self.txt_med("Clear Filters").size(13).color(p.text_muted))
                    .padding([8, 13])
                    .style(pill_button_style(p))
                    .on_press(Message::HistoryClearFilters),
            );
        }
        head_row = head_row.push(
            button(
                self.txt_med(if self.history_select_mode {
                    "Done"
                } else {
                    "Select"
                })
                .size(14)
                .color(if self.history_select_mode {
                    p.accent
                } else {
                    p.text_primary
                }),
            )
            .padding([8, 15])
            .style(pill_toggle_style(p, self.history_select_mode))
            .on_press(Message::ToggleHistorySelectMode),
        );
        content = content.push(head_row);

        // Filters row: search + work dropdown + volume dropdown (when present) + chapter number
        let mut filter_row = row![
            text_input("Search history...", &self.history_search_query)
                .on_input(Message::HistorySearchChanged)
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
                .width(Length::Fixed((avail_w * 0.34).clamp(180.0, 320.0))),
            iced::widget::pick_list(work_opts, Some(selected_work), |choice| {
                if choice == "All Works" {
                    Message::HistoryFilterWorkChanged(None)
                } else {
                    Message::HistoryFilterWorkChanged(Some(choice))
                }
            })
            .padding([9, 12])
            .text_size(13)
            .width(Length::Fixed(185.0)),
        ]
        .spacing(10)
        .align_y(Alignment::Center);

        if !vols_list.is_empty() {
            filter_row = filter_row.push(
                iced::widget::pick_list(vol_opts, Some(selected_vol), |choice| {
                    if choice == "All Volumes" {
                        Message::HistoryFilterVolumeChanged(None)
                    } else {
                        let raw = choice.strip_prefix("Vol ").unwrap_or(&choice).to_string();
                        Message::HistoryFilterVolumeChanged(Some(raw))
                    }
                })
                .padding([9, 12])
                .text_size(13)
                .width(Length::Fixed(130.0)),
            );
        }

        filter_row = filter_row.push(
            text_input("Ch #...", &self.history_filter_number)
                .on_input(Message::HistoryFilterNumberChanged)
                .padding([10, 12])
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
                .width(Length::Fixed(104.0)),
        );
        content = content.push(filter_row);

        // Select mode toolbar
        if self.history_select_mode {
            let sel_cnt = self.history_selected.len();
            let mut sel_bar = row![
                self.txt_semi(format!("{sel_cnt} selected"))
                    .size(13)
                    .color(if sel_cnt > 0 { p.accent } else { p.text_muted }),
                button(self.txt_med("Select Page").size(12))
                    .padding([6, 12])
                    .style(pill_button_style(p))
                    .on_press(Message::HistorySelectAllVisible),
            ]
            .spacing(8)
            .align_y(Alignment::Center);
            if sel_cnt > 0 {
                sel_bar = sel_bar
                    .push(
                        button(self.txt_med("Filter by Work").size(12).color(p.accent))
                            .padding([6, 12])
                            .style(pill_button_style(p))
                            .on_press(Message::HistoryFilterBySelectedWork),
                    )
                    .push(
                        button(self.txt_med("Mark Read").size(12))
                            .padding([6, 12])
                            .style(pill_button_style(p))
                            .on_press(Message::HistoryMarkSelectedRead(true)),
                    )
                    .push(
                        button(self.txt_med("Mark Unread").size(12))
                            .padding([6, 12])
                            .style(pill_button_style(p))
                            .on_press(Message::HistoryMarkSelectedRead(false)),
                    )
                    .push(
                        button(
                            self.txt_med("Remove")
                                .size(12)
                                .color(Color::from_rgb8(255, 105, 97)),
                        )
                        .padding([6, 12])
                        .style(pill_button_style(p))
                        .on_press(Message::HistoryDeleteSelected),
                    )
                    .push(
                        button(self.txt_med("Clear").size(12).color(p.text_muted))
                            .padding([6, 10])
                            .style(icon_button_style(p))
                            .on_press(Message::HistoryClearSelection),
                    );
            }
            content = content.push(
                container(sel_bar)
                    .padding([8, 12])
                    .width(Length::Fill)
                    .style(grouped_card_style(p)),
            );
        }

        if slice.is_empty() {
            content = content.push(
                container(
                    column![
                        icon(IconKind::Book, 36.0),
                        self.txt_semi("No matching history")
                            .size(18)
                            .color(p.text_primary),
                        self.txt("Items you read from your Library stay here with their thumbnails even if deleted.")
                            .size(14)
                            .color(p.text_muted),
                    ]
                    .spacing(10)
                    .align_x(Alignment::Center),
                )
                .width(Length::Fill)
                .padding([52, 24])
                .align_x(Horizontal::Center)
                .style(grouped_card_style(p)),
            );
        } else {
            let mut list_col = Column::new().spacing(10);
            for entry in slice {
                let exists = Path::new(&entry.chapter_path).exists();
                let when = aether_core::tracking::format_relative_with_device(
                    entry.read_at,
                    now_secs,
                    entry.device.as_deref(),
                );
                let badge = aether_core::extract_chapter_badge(&entry.chapter_title, 0);
                let cover = entry
                    .thumb_file
                    .as_ref()
                    .and_then(|tf| self.history_covers.get(tf));

                let is_sel = self
                    .history_selected
                    .contains(&(entry.folder_key.clone(), entry.chapter_key.clone()));

                let thumb: Element<'_, Message> = if let Some((_, _, handle)) = cover {
                    iced_image(handle.clone())
                        .width(Length::Fixed(64.0))
                        .height(Length::Fixed(92.0))
                        .content_fit(ContentFit::Fill)
                        .into()
                } else {
                    self.fixed_cover_placeholder(p, IconKind::Book, 64.0, 92.0, 9.0)
                };

                let status_el: Element<'_, Message> = if entry.completed {
                    self.txt_med(format!("{} · Read", badge))
                        .size(13)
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
                    .size(13)
                    .color(p.accent)
                    .into()
                } else {
                    self.txt(format!("{} · P.{}", badge, entry.page + 1))
                        .size(13)
                        .color(p.text_muted)
                        .into()
                };

                let mut right_meta = row![status_el].spacing(10).align_y(Alignment::Center);
                if !exists {
                    right_meta = right_meta.push(
                        container(
                            self.txt_med("Deleted")
                                .size(12)
                                .color(Color::from_rgb8(255, 159, 10)),
                        )
                        .padding([3, 9])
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

                let mut inner = row![].spacing(14).align_y(Alignment::Center);
                if self.history_select_mode {
                    let dot = container(
                        self.txt_bold(if is_sel { "✓" } else { "" })
                            .size(13)
                            .color(Color::WHITE),
                    )
                    .width(Length::Fixed(24.0))
                    .height(Length::Fixed(24.0))
                    .align_x(Horizontal::Center)
                    .align_y(Vertical::Center)
                    .style(move |_| container::Style {
                        background: Some(Background::Color(if is_sel {
                            p.accent
                        } else {
                            Color::from_rgba(1.0, 1.0, 1.0, 0.08)
                        })),
                        border: Border {
                            color: if is_sel {
                                Color::WHITE
                            } else {
                                Color::from_rgba(1.0, 1.0, 1.0, 0.4)
                            },
                            width: 1.5,
                            radius: 12.0.into(),
                        },
                        ..Default::default()
                    });
                    inner = inner.push(dot);
                }
                inner = inner
                    .push(thumb)
                    .push(
                        column![
                            self.txt_bold(Self::truncate_home_title(&entry.chapter_title, 42))
                                .size(17)
                                .color(if exists { p.text_primary } else { p.text_muted })
                                .wrapping(Wrapping::None),
                            self.txt(Self::truncate_home_title(&entry.folder_name, 42))
                                .size(14)
                                .color(p.text_muted)
                                .wrapping(Wrapping::None),
                            self.txt(when).size(13).color(p.text_muted),
                        ]
                        .spacing(4)
                        .width(Length::Fill),
                    )
                    .push(right_meta);

                if self.history_select_mode {
                    list_col = list_col.push(
                        button(inner)
                            .width(Length::Fill)
                            .padding(8)
                            .style(move |_t, status| {
                                let bg = if is_sel {
                                    Color::from_rgba(p.accent.r, p.accent.g, p.accent.b, 0.22)
                                } else if matches!(status, button::Status::Hovered) {
                                    if p.is_light {
                                        Color::from_rgba(0.0, 0.0, 0.0, 0.055)
                                    } else {
                                        Color::from_rgba(1.0, 1.0, 1.0, 0.068)
                                    }
                                } else {
                                    Color::TRANSPARENT
                                };
                                button::Style {
                                    background: Some(Background::Color(bg)),
                                    text_color: p.text_primary,
                                    border: Border {
                                        color: if is_sel { p.accent } else { Color::TRANSPARENT },
                                        width: if is_sel { 1.5 } else { 0.0 },
                                        radius: 12.0.into(),
                                    },
                                    ..Default::default()
                                }
                            })
                            .on_press(Message::HistoryToggleSelectItem(
                                entry.folder_key.clone(),
                                entry.chapter_key.clone(),
                            )),
                    );
                } else if exists {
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

            // Numbered pagination bar (50 items per page)
            let mut pager = row![
                self.txt(format!("Showing {}–{} of {}", start + 1, end, total))
                    .size(13)
                    .color(p.text_muted),
                horizontal_space(),
            ]
            .spacing(6)
            .align_y(Alignment::Center);

            if total_pages > 1 {
                pager = pager.push(
                    button(self.txt_med("‹").size(14))
                        .padding([6, 11])
                        .style(pill_button_style(p))
                        .on_press_maybe(page.checked_sub(1).map(Message::HistoryPageChanged)),
                );
                let mut page_nums: Vec<Option<usize>> = Vec::new();
                for i in 0..total_pages {
                    let show = i == 0
                        || i + 1 == total_pages
                        || i.abs_diff(page) <= 2;
                    if show {
                        page_nums.push(Some(i));
                    } else if page_nums.last() != Some(&None) {
                        page_nums.push(None);
                    }
                }
                for slot in page_nums {
                    match slot {
                        Some(pi) => {
                            pager = pager.push(
                                button(self.txt_med(format!("{}", pi + 1)).size(13))
                                    .padding([6, 11])
                                    .style(pill_toggle_style(p, pi == page))
                                    .on_press(Message::HistoryPageChanged(pi)),
                            );
                        }
                        None => {
                            pager = pager.push(
                                self.txt("…").size(13).color(p.text_muted),
                            );
                        }
                    }
                }
                pager = pager.push(
                    button(self.txt_med("›").size(14))
                        .padding([6, 11])
                        .style(pill_button_style(p))
                        .on_press_maybe(
                            (page + 1 < total_pages).then_some(Message::HistoryPageChanged(page + 1)),
                        ),
                );
            }
            content = content.push(pager);
        }

        content = content.push(vertical_space().height(Length::Fixed(34.0)));

        scrollable(content)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }

    /// 5-column desktop poster grid that dynamically reflows down cleanly in Hyprland tiling
    /// without stretching cards horizontally or overflowing the window!
    fn view_manga_poster_grid<'a>(
        &'a self,
        p: UiPalette,
        works: &[MangaWorkSummary],
        avail_w: f32,
    ) -> Element<'a, Message> {
        let gap: f32 = if self.window_width < 820.0 { 16.0 } else { 24.0 };
        let min_item_w: f32 = if self.window_width < 700.0 { 150.0 } else { 245.0 };
        let max_item_w: f32 = 345.0;
        let max_cols: f32 = if avail_w > 1850.0 { 5.0 } else { 4.0 };

        let cols = ((avail_w + gap) / (min_item_w + gap))
            .floor()
            .clamp(1.0, max_cols) as usize;
        let item_w = ((avail_w - gap * (cols.saturating_sub(1) as f32)) / cols as f32)
            .clamp(132.0, max_item_w)
            .min(avail_w)
            .floor();
        let cover_w = (item_w - 12.0).max(118.0);
        let cover_h = (cover_w * 1.42).round();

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
                        self.fixed_cover_placeholder(
                            p,
                            if self.library_section == LibrarySection::Novels {
                                IconKind::Novel
                            } else {
                                IconKind::Book
                            },
                            cover_w,
                            cover_h,
                            12.0,
                        )
                    };

                let meta_label = if work.total_chapters > 0 {
                    format!("{}/{} read", work.completed_count, work.total_chapters)
                } else {
                    work.root_label.clone()
                };

                let hover_bg = if p.is_light {
                    Color::from_rgba(0.0, 0.0, 0.0, 0.055)
                } else {
                    Color::from_rgba(1.0, 1.0, 1.0, 0.068)
                };

                let more_btn = tip(
                    button(icon(IconKind::MoreHorizontal, 18.0))
                        .padding([4, 7])
                        .style(card_more_button_style(p))
                        .on_press(Message::OpenSeriesContextMenu {
                            folder_path: work.folder_path.clone(),
                        }),
                    "Actions",
                    iced::widget::tooltip::Position::Top,
                );

                let card = HoverCard::new(
                    container(
                        column![
                            button(
                                column![
                                    poster,
                                    self.txt_bold(Self::truncate_home_title(&work.display_name, 22))
                                        .size(18)
                                        .color(p.text_primary)
                                        .wrapping(Wrapping::None),
                                ]
                                .spacing(9)
                                .width(Length::Fixed(cover_w)),
                            )
                            .padding(0)
                            .style(transparent_button_style(p))
                            .on_press(Message::OpenTrackedSeries {
                                folder_path: work.folder_path.clone(),
                                resume_directly: false,
                            }),
                            row![
                                self.txt(meta_label)
                                    .size(14)
                                    .color(p.text_muted)
                                    .wrapping(Wrapping::None),
                                horizontal_space(),
                                more_btn,
                            ]
                            .width(Length::Fixed(cover_w))
                            .align_y(Alignment::Center),
                        ]
                        .spacing(2)
                        .width(Length::Fixed(cover_w)),
                    )
                    .width(Length::Fixed(item_w))
                    .padding(6),
                    hover_bg,
                    14.0,
                );

                r = r.push(card);
            }
            grid = grid.push(r);
        }

        grid.into()
    }

    fn view_empty_library_cta(&self, p: UiPalette) -> Element<'_, Message> {
        let is_novels = self.library_section == LibrarySection::Novels;
        container(
            column![
                icon(
                    if is_novels {
                        IconKind::Novel
                    } else {
                        IconKind::Book
                    },
                    42.0
                ),
                self.txt_bold(if is_novels {
                    "Your Novels & Light Novel Reader"
                } else {
                    "Your Manga & PDF Reader"
                })
                .size(23)
                .color(p.text_primary),
                self.txt(if is_novels {
                    "Add a Novels folder to read PDFs and CBZs with smart dark mode that keeps illustrations intact."
                } else {
                    "Add a Manga folder, open a PDF/CBZ, or drop any image anywhere to view it instantly."
                })
                .size(14)
                .color(p.text_muted),
                row![
                    button(
                        row![
                            icon(IconKind::PlusFolder, 16.0),
                        self.txt_semi(if is_novels {
                            "Add Novel"
                        } else {
                            "Add Manga"
                        })
                        .size(15)
                        .color(p.accent),
                        ]
                        .spacing(8)
                        .align_y(Alignment::Center),
                    )
                    .padding([12, 22])
                    .style(pill_button_style(p))
                    .on_press(if is_novels {
                        Message::AddNovelWork
                    } else {
                        Message::AddMangaWork
                    }),
                    button(
                        row![icon(IconKind::OpenFile, 16.0), self.txt("Open File").size(14)]
                            .spacing(8)
                            .align_y(Alignment::Center),
                    )
                    .padding([11, 20])
                    .style(pill_button_style(p))
                    .on_press(Message::RequestOpenFiles),
                ]
                .spacing(12),
            ]
            .spacing(16)
            .align_x(Alignment::Center),
        )
        .width(Length::Fill)
        .padding([56, 24])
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
