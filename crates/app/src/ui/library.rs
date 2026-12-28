use crate::app::messages::{LibraryFilterMode, LibraryItemKind, Message};
use crate::app::AetherApp;
use crate::icons::{icon, IconKind};
use crate::theme::{
    canvas_backdrop_style, icon_button_style, pill_button_style, pill_toggle_style,
};
use crate::ui::{tip, u_text_font};
use crate::widgets::library_grid::{LibraryCardData, VirtualLibraryGrid};
use iced::widget::{button, column, container, horizontal_space, row, text_input};
use iced::{Alignment, Background, Border, Color, Element, Length};

fn format_size_short(bytes: u64) -> String {
    if bytes == 0 {
        return String::new();
    }
    const MB: f64 = 1024.0 * 1024.0;
    const KB: f64 = 1024.0;
    if bytes as f64 >= MB {
        format!("{:.1} MB", bytes as f64 / MB)
    } else if bytes as f64 >= KB {
        format!("{:.0} KB", bytes as f64 / KB)
    } else {
        format!("{} B", bytes)
    }
}

impl AetherApp {
    /// Clean, borderless Panels-style Manga / CBZ / PDF Library Grid directly on pure OLED black.
    pub fn view_library_grid(&self) -> Element<'_, Message> {
        let p = self.palette;
        let folder_path = self.library_root.clone();
        let folder_name = self
            .library_root
            .as_ref()
            .and_then(|d| d.file_name())
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "Library".into());

        let tracked = self.is_current_folder_tracked();
        let pinned = self.is_current_folder_pinned();
        let (completed_count, total_count) = self.library_stats();
        let filtered_indices = self.filtered_library_indices();
        let filtered_count = filtered_indices.len();

        let (resume_icon, resume_label) = if let Some(sess) = &self.last_reading_session {
            let page_part = if sess.total_pages > 0 {
                format!("P.{}/{}", sess.page_index + 1, sess.total_pages)
            } else {
                format!("P.{}", sess.page_index + 1)
            };
            (
                IconKind::ArrowLeft,
                format!("Resume · {}", page_part),
            )
        } else if let Some(idx) = self.tracked_resume_entry_index() {
            if let Some(entry) = self.library_items.get(idx) {
                let pg = entry.saved_page.map(|n| n + 1).unwrap_or(1);
                (
                    IconKind::Play,
                    format!(
                        "Resume · {} (P.{})",
                        Self::truncate_title_lib(&entry.title, 16),
                        pg
                    ),
                )
            } else {
                (IconKind::Play, "Resume".into())
            }
        } else if !self.library_items.is_empty() {
            (IconKind::Play, "Start Reading".into())
        } else {
            (IconKind::Play, "Open".into())
        };

        let back_is_parent = self.library_parent_inside_roots().is_some();
        let back_btn = tip(
            button(icon(IconKind::ArrowLeft, 16.0))
                .padding([6, 8])
                .style(icon_button_style(p))
                .on_press(Message::NavigateUpLibraryFolder),
            if back_is_parent {
                "Up One Folder"
            } else {
                "Back to Reading Now"
            },
            iced::widget::tooltip::Position::Bottom,
        );

        let pin_btn = folder_path.clone().map(|fp| {
            tip(
                button(icon(
                    if pinned {
                        IconKind::PinFilled
                    } else {
                        IconKind::Pin
                    },
                    14.0,
                ))
                .padding([6, 8])
                .style(icon_button_style(p))
                .on_press(Message::TogglePinFolder(fp)),
                if pinned {
                    "Unpin from sidebar"
                } else {
                    "Pin to sidebar"
                },
                iced::widget::tooltip::Position::Bottom,
            )
        });

        let track_btn = tip(
            button(icon(
                if tracked {
                    IconKind::StarFilled
                } else {
                    IconKind::StarOutline
                },
                15.0,
            ))
            .padding([6, 8])
            .style(icon_button_style(p))
            .on_press(Message::ToggleTrackCurrentFolder),
            if tracked {
                "Tracking enabled (click to pause)"
            } else {
                "Track reading progress"
            },
            iced::widget::tooltip::Position::Bottom,
        );

        let mut heading_row = row![
            back_btn,
            self.txt_bold(folder_name).size(36).color(p.text_primary),
        ]
        .spacing(12)
        .align_y(Alignment::Center);

        if let Some(pb) = pin_btn {
            heading_row = heading_row.push(pb);
        }
        heading_row = heading_row.push(track_btn);

        let resume_btn = button(
            row![
                icon(resume_icon, 14.0),
                self.txt_med(resume_label).size(14).color(p.accent),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        )
        .padding([8, 15])
        .style(pill_button_style(p))
        .on_press(Message::ResumeReading);

        let search_box = text_input("Filter...", &self.library_filter)
            .on_input(Message::LibraryFilterChanged)
            .padding([8, 13])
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
            .width(Length::Fixed(180.0));

        let blur_unread = self.is_current_folder_blur_unread();
        let blur_btn = if blur_unread {
            button(self.txt_med("Unblur").size(14).color(p.accent))
                .padding([8, 15])
                .style(pill_toggle_style(p, true))
                .on_press(Message::ToggleBlurUnreadCurrentFolder)
        } else {
            button(self.txt_med("Blur Unread").size(14).color(p.text_primary))
                .padding([8, 15])
                .style(pill_button_style(p))
                .on_press(Message::ToggleBlurUnreadCurrentFolder)
        };

        let select_btn = if self.library_select_mode {
            button(self.txt_semi("Done").size(14).color(p.accent))
                .padding([8, 15])
                .style(pill_toggle_style(p, true))
                .on_press(Message::ToggleLibrarySelectMode)
        } else {
            button(self.txt_med("Select").size(14).color(p.text_primary))
                .padding([8, 15])
                .style(pill_button_style(p))
                .on_press(Message::ToggleLibrarySelectMode)
        };

        let is_compact = self.window_width < 1020.0;
        let pad_x = if self.window_width < 820.0 { 18 } else { 34 };

        let mut sub_row = row![].spacing(8).align_y(Alignment::Center);
        if self.library_select_mode || !self.library_selected.is_empty() {
            let sel_count = self.library_selected.len();
            let sel_paths: Vec<std::path::PathBuf> = self
                .library_selected
                .iter()
                .filter_map(|&i| self.library_items.get(i).map(|e| e.path.clone()))
                .collect();
            let first_fav_path = sel_paths.first().cloned();
            let status_txt = if sel_count == 0 {
                "Click chapters to select · Shift+Click for range".to_string()
            } else {
                format!("{} selected", sel_count)
            };
            sub_row = sub_row
                .push(
                    self.txt_semi(status_txt)
                        .size(12)
                        .color(if sel_count == 0 { p.text_muted } else { p.accent }),
                )
                .push(
                    button(self.txt_med("Select All").size(12))
                        .padding([5, 11])
                        .style(pill_button_style(p))
                        .on_press(Message::LibrarySelectAll),
                );
            if sel_count > 0 {
                sub_row = sub_row
                    .push(
                        button(self.txt_med("Mark Read").size(12))
                            .padding([5, 11])
                            .style(pill_button_style(p))
                            .on_press(Message::ContextMarkSelectedRead(true)),
                    )
                    .push(
                        button(self.txt_med("Mark Unread").size(12))
                            .padding([5, 11])
                            .style(pill_button_style(p))
                            .on_press(Message::ContextMarkSelectedRead(false)),
                    );
                if let Some(fp) = first_fav_path {
                    sub_row = sub_row.push(
                        button(self.txt_med("Favorite").size(12))
                            .padding([5, 11])
                            .style(pill_button_style(p))
                            .on_press(Message::ContextToggleFavorite(fp)),
                    );
                }
                sub_row = sub_row
                    .push(
                        button(self.txt_med("Hide").size(12))
                            .padding([5, 11])
                            .style(pill_button_style(p))
                            .on_press(Message::ContextHidePaths(sel_paths.clone())),
                    )
                    .push(
                        button(
                            self.txt_med("Delete")
                                .size(12)
                                .color(Color::from_rgb8(255, 105, 97)),
                        )
                        .padding([5, 11])
                        .style(pill_button_style(p))
                        .on_press(Message::ContextDeleteChapters(sel_paths)),
                    )
                    .push(
                        button(self.txt_med("Clear").size(12).color(p.text_muted))
                            .padding([5, 11])
                            .style(icon_button_style(p))
                            .on_press(Message::LibraryClearSelection),
                    );
            }
            sub_row = sub_row.push(
                button(self.txt_semi("Done").size(12).color(p.accent))
                    .padding([5, 11])
                    .style(pill_toggle_style(p, true))
                    .on_press(Message::ToggleLibrarySelectMode),
            );
        } else if tracked {
            let unread_count = total_count.saturating_sub(completed_count);
            sub_row = sub_row
                .push(
                    button(self.txt_med("All").size(12))
                        .padding([5, 11])
                        .style(pill_toggle_style(
                            p,
                            self.library_filter_mode == LibraryFilterMode::All,
                        ))
                        .on_press(Message::SetLibraryFilterMode(LibraryFilterMode::All)),
                )
                .push(
                    button(self.txt_med(format!("Unread {}", unread_count)).size(12))
                        .padding([5, 11])
                        .style(pill_toggle_style(
                            p,
                            self.library_filter_mode == LibraryFilterMode::Unread,
                        ))
                        .on_press(Message::SetLibraryFilterMode(LibraryFilterMode::Unread)),
                );
        }
        sub_row = sub_row
            .push(horizontal_space())
            .push(
                u_text_font(
                    if tracked {
                        format!(
                            "{} of {} chapters · {} read",
                            filtered_count, total_count, completed_count
                        )
                    } else {
                        format!("{} items", total_count)
                    },
                    self.font_set.regular,
                )
                .size(12)
                .color(p.text_muted),
            );

        let header_top: iced::Element<'_, Message> = if is_compact {
            column![
                heading_row,
                row![resume_btn, select_btn, blur_btn, search_box]
                    .spacing(10)
                    .align_y(Alignment::Center),
            ]
            .spacing(10)
            .width(Length::Fill)
            .into()
        } else {
            row![
                heading_row,
                horizontal_space(),
                resume_btn,
                select_btn,
                blur_btn,
                search_box,
            ]
            .spacing(12)
            .align_y(Alignment::Center)
            .width(Length::Fill)
            .into()
        };

        let breadcrumbs = self.library_breadcrumbs();
        let crumb_len = breadcrumbs.len();
        let crumb_row: Option<iced::Element<'_, Message>> = if crumb_len > 1 {
            let mut r = row![].spacing(6).align_y(Alignment::Center);
            for (i, (label, path)) in breadcrumbs.into_iter().enumerate() {
                if i > 0 {
                    r = r.push(self.txt("›").size(13).color(p.text_muted));
                }
                let is_last = i + 1 == crumb_len;
                if is_last {
                    r = r.push(self.txt_med(label).size(13).color(p.text_primary));
                } else {
                    r = r.push(
                        button(self.txt(label).size(13).color(p.accent))
                            .padding([2, 6])
                            .style(icon_button_style(p))
                            .on_press(Message::OpenTrackedSeries {
                                folder_path: path,
                                resume_directly: false,
                            }),
                    );
                }
            }
            Some(r.into())
        } else {
            None
        };

        let mut header_col = column![header_top].spacing(10).width(Length::Fill);
        if let Some(cr) = crumb_row {
            header_col = header_col.push(cr);
        }
        if let Some(job_banner) = self.view_dark_mode_job_banner(p) {
            header_col = header_col.push(job_banner);
        }
        header_col = header_col.push(sub_row);

        let hero_header = container(header_col)
            .padding([20, pad_x])
            .width(Length::Fill)
            .style(canvas_backdrop_style(p));

        let highlight_idx = self.active_library_highlight_index();
        let grid_widget = VirtualLibraryGrid {
            item_count: filtered_count,
            scroll_y: self.library_scroll_y,
            tracked,
            select_mode: self.library_select_mode,
            selected: &self.library_selected,
            bg_color: p.bg_canvas,
            card_bg_color: p.bg_card,
            accent_color: p.accent,
            text_primary: p.text_primary,
            text_muted: p.text_muted,
            font_bold: self.font_set.bold,
            font_regular: self.font_set.regular,
            card_for: Box::new(move |pos: usize| {
                let entry_idx = filtered_indices[pos];
                let entry = &self.library_items[entry_idx];
                let should_blur = blur_unread && !entry.completed;
                let cover = if should_blur {
                    self.library_blurred_covers.peek(&entry.path).cloned()
                } else {
                    self.library_covers.peek(&entry.path).cloned()
                };
                let is_active = highlight_idx == Some(entry_idx);
                let progress_ratio = if entry.kind == LibraryItemKind::SubFolder {
                    if entry.sub_total > 0 && entry.sub_completed > 0 {
                        Some((entry.sub_completed as f32 / entry.sub_total as f32).clamp(0.0, 1.0))
                    } else {
                        None
                    }
                } else {
                    match (entry.completed, entry.saved_page, entry.total_pages) {
                        (true, _, _) => Some(1.0),
                        (false, Some(pg), Some(tot)) if tot > 0 => {
                            Some(((pg + 1) as f32 / tot as f32).clamp(0.0, 1.0))
                        }
                        _ => None,
                    }
                };
                let size_str = format_size_short(entry.file_size_bytes);
                let pages_str = match entry.total_pages {
                    Some(t) if t > 0 => format!("{} pages", t),
                    _ => String::new(),
                };
                let meta_line = if entry.kind == LibraryItemKind::SubFolder {
                    if entry.sub_total > 0 {
                        format!("{} items · {}/{} read", entry.sub_total, entry.sub_completed, entry.sub_total)
                    } else {
                        "Folder".to_string()
                    }
                } else if entry.completed {
                    if !size_str.is_empty() && !pages_str.is_empty() {
                        format!("{} · {} · Read", size_str, pages_str)
                    } else if !pages_str.is_empty() {
                        format!("{} · Read", pages_str)
                    } else {
                        "Read".to_string()
                    }
                } else if let Some(r) = progress_ratio {
                    let pct = (r * 100.0).round() as u32;
                    if !size_str.is_empty() && !pages_str.is_empty() {
                        format!("{} · {} · {}%", size_str, pages_str, pct)
                    } else if !pages_str.is_empty() {
                        format!("{} · {}%", pages_str, pct)
                    } else {
                        format!("{}%", pct)
                    }
                } else if !size_str.is_empty() && !pages_str.is_empty() {
                    format!("{} · {}", size_str, pages_str)
                } else if !size_str.is_empty() {
                    format!("{} · {}", size_str, entry.kind.badge())
                } else {
                    match entry.kind {
                        LibraryItemKind::ImageFolder => "Images".to_string(),
                        other => other.badge().to_string(),
                    }
                };
                LibraryCardData {
                    entry_index: entry_idx,
                    chapter_badge: entry.chapter_badge.clone(),
                    title: entry.title.clone(),
                    badge: entry.kind.badge(),
                    cover,
                    is_active,
                    is_completed: entry.completed,
                    is_new: entry.is_new,
                    is_favorite: entry.is_favorite,
                    progress_ratio,
                    meta_line,
                }
            }),
        };

        container(
            column![hero_header, Element::from(grid_widget)]
                .width(Length::Fill)
                .height(Length::Fill),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .style(canvas_backdrop_style(p))
        .into()
    }

    fn truncate_title_lib(s: &str, max_chars: usize) -> String {
        let count = s.chars().count();
        if count <= max_chars {
            return s.to_string();
        }
        let head: String = s.chars().take(max_chars.saturating_sub(1)).collect();
        format!("{}…", head)
    }
}
