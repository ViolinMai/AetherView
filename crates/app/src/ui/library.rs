use crate::app::messages::{LibraryFilterMode, LibraryItemKind, Message};
use crate::app::AetherApp;
use crate::icons::{icon, IconKind};
use crate::theme::{accent_button_style, canvas_backdrop_style, pill_toggle_style};
use crate::ui::{tip, u_text};
use crate::widgets::library_grid::{LibraryCardData, VirtualLibraryGrid};
use iced::widget::{
    button, column, container, horizontal_space, row, text_input, Column,
};
use iced::{Alignment, Background, Border, Color, Element, Length};

impl AetherApp {
    /// GPU-Virtualized Manga / CBZ / PDF / Image-Folder Library Grid with Hero Header,
    /// persistent tracking stats, Resume button, and instant portrait cover cards.
    pub fn view_library_grid(&self) -> Element<'_, Message> {
        let p = self.palette;
        let folder_name = self
            .library_root
            .as_ref()
            .and_then(|d| d.file_name())
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "Library".into());

        let tracked = self.is_current_folder_tracked();
        let (completed_count, total_count) = self.library_stats();
        let filtered_indices = self.filtered_library_indices();
        let filtered_count = filtered_indices.len();

        let pct = if total_count > 0 {
            ((completed_count as f32 / total_count as f32) * 100.0).round() as u32
        } else {
            0
        };

        // Determine best Resume / Back button label
        let (resume_icon, resume_label) = if let Some(sess) = &self.last_reading_session {
            let page_part = if sess.total_pages > 0 {
                format!("P.{}/{}", sess.page_index + 1, sess.total_pages)
            } else {
                format!("P.{}", sess.page_index + 1)
            };
            (
                IconKind::ArrowLeft,
                format!("Back  ·  {}  ·  {}", Self::truncate_title_lib(&sess.title, 22), page_part),
            )
        } else if let Some(idx) = self.tracked_resume_entry_index() {
            if let Some(entry) = self.library_items.get(idx) {
                let pg = entry.saved_page.map(|n| n + 1).unwrap_or(1);
                (
                    IconKind::Play,
                    format!("Resume  ·  {}  ·  P.{}", Self::truncate_title_lib(&entry.title, 22), pg),
                )
            } else {
                (IconKind::Play, "Resume Reading".into())
            }
        } else if !self.library_items.is_empty() {
            (IconKind::Play, "Start Reading".into())
        } else {
            (IconKind::Play, "Open".into())
        };

        let star_btn = tip(
            button(
                row![
                    icon(
                        if tracked {
                            IconKind::StarFilled
                        } else {
                            IconKind::StarOutline
                        },
                        15.0,
                    ),
                    u_text(if tracked { "Tracked" } else { "Track Series" }).size(12),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .padding([6, 12])
            .style(pill_toggle_style(p, tracked))
            .on_press(Message::ToggleTrackCurrentFolder),
            if tracked {
                "Stop tracking reading progress for this folder"
            } else {
                "Track reading progress, Read badges & auto-resume for this folder"
            },
            iced::widget::tooltip::Position::Bottom,
        );

        let stats_text = if tracked {
            format!(
                "{} chapters   ·   {} read   ·   {}% complete   ·   Right-click a card to toggle Read",
                total_count, completed_count, pct
            )
        } else {
            format!("{} items in folder", total_count)
        };

        let mut title_block = Column::new()
            .spacing(4)
            .push(
                row![
                    u_text(folder_name).size(24).color(p.text_primary),
                    star_btn,
                ]
                .spacing(12)
                .align_y(Alignment::Center),
            )
            .push(u_text(stats_text).size(12).color(p.text_muted));

        if tracked && total_count > 0 {
            let ratio = (completed_count as f32 / total_count as f32).clamp(0.0, 1.0);
            let fill_portions = (ratio * 1000.0).round() as u16;
            let rest_portions = 1000u16.saturating_sub(fill_portions);
            let bar = row![
                container(horizontal_space())
                    .width(Length::FillPortion(fill_portions.max(if ratio > 0.0 { 1 } else { 0 })))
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
                    .width(Length::FillPortion(rest_portions.max(1)))
                    .height(Length::Fixed(4.0)),
            ]
            .width(Length::Fixed(280.0))
            .height(Length::Fixed(4.0));

            title_block = title_block.push(
                container(bar)
                    .width(Length::Fixed(280.0))
                    .height(Length::Fixed(4.0))
                    .style(move |_| container::Style {
                        background: Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.10))),
                        border: Border {
                            radius: 2.0.into(),
                            ..Default::default()
                        },
                        ..Default::default()
                    }),
            );
        }

        let resume_btn = button(
            row![
                icon(resume_icon, 14.0),
                u_text(resume_label).size(12),
            ]
            .spacing(7)
            .align_y(Alignment::Center),
        )
        .padding([8, 16])
        .style(accent_button_style(p))
        .on_press(Message::ResumeReading);

        let mut controls_col = Column::new().spacing(8).align_x(Alignment::End);
        controls_col = controls_col.push(
            row![
                resume_btn,
                text_input("Filter chapters...", &self.library_filter)
                    .on_input(Message::LibraryFilterChanged)
                    .width(Length::Fixed(220.0))
                    .size(12),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        );

        if tracked {
            let mode_btn = |mode: LibraryFilterMode, label: &'static str| {
                button(u_text(label).size(11))
                    .padding([4, 10])
                    .style(pill_toggle_style(p, self.library_filter_mode == mode))
                    .on_press(Message::SetLibraryFilterMode(mode))
            };
            let unread_count = total_count.saturating_sub(completed_count);
            controls_col = controls_col.push(
                row![
                    u_text(format!("Showing {}/{}", filtered_count, total_count))
                        .size(11)
                        .color(p.text_muted),
                    mode_btn(LibraryFilterMode::All, "All"),
                    button(u_text(format!("Unread ({})", unread_count)).size(11))
                        .padding([4, 10])
                        .style(pill_toggle_style(
                            p,
                            self.library_filter_mode == LibraryFilterMode::Unread,
                        ))
                        .on_press(Message::SetLibraryFilterMode(LibraryFilterMode::Unread)),
                    button(u_text(format!("Read ({})", completed_count)).size(11))
                        .padding([4, 10])
                        .style(pill_toggle_style(
                            p,
                            self.library_filter_mode == LibraryFilterMode::Read,
                        ))
                        .on_press(Message::SetLibraryFilterMode(LibraryFilterMode::Read)),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            );
        }

        let hero_header = container(
            row![title_block, horizontal_space(), controls_col]
                .spacing(16)
                .align_y(Alignment::Center)
                .width(Length::Fill),
        )
        .padding([16, 24])
        .width(Length::Fill)
        .style(move |_| container::Style {
            background: Some(Background::Color(p.bg_bar)),
            border: Border {
                color: p.border,
                width: 1.0,
                radius: 0.0.into(),
            },
            ..Default::default()
        });

        let highlight_idx = self.active_library_highlight_index();
        let grid_widget = VirtualLibraryGrid {
            item_count: filtered_count,
            scroll_y: self.library_scroll_y,
            tracked,
            bg_color: p.bg_canvas,
            card_bg_color: p.bg_sidebar,
            border_color: p.border,
            accent_color: p.accent,
            text_primary: p.text_primary,
            text_muted: p.text_muted,
            card_for: Box::new(move |pos: usize| {
                let entry_idx = filtered_indices[pos];
                let entry = &self.library_items[entry_idx];
                let badge_color = match entry.kind {
                    LibraryItemKind::Cbz => p.accent,
                    LibraryItemKind::Pdf => Color::from_rgb8(248, 113, 113),
                    LibraryItemKind::ImageFolder => Color::from_rgb8(74, 222, 128),
                };
                let cover = self.library_covers.peek(&entry.path).cloned();
                let is_active = highlight_idx == Some(entry_idx);
                let progress_ratio = match (entry.completed, entry.saved_page, entry.total_pages) {
                    (true, _, _) => Some(1.0),
                    (false, Some(pg), Some(tot)) if tot > 0 => {
                        Some(((pg + 1) as f32 / tot as f32).clamp(0.0, 1.0))
                    }
                    _ => None,
                };
                let progress_label = if entry.completed {
                    "Completed".to_string()
                } else {
                    match (entry.saved_page, entry.total_pages) {
                        (Some(pg), Some(tot)) if tot > 0 => format!("P.{} / {}", pg + 1, tot),
                        (Some(pg), None) => format!("P.{}", pg + 1),
                        _ => String::new(),
                    }
                };
                LibraryCardData {
                    entry_index: entry_idx,
                    chapter_badge: entry.chapter_badge.clone(),
                    title: entry.title.clone(),
                    badge: entry.kind.badge(),
                    badge_color,
                    cover,
                    is_active,
                    is_completed: entry.completed,
                    progress_ratio,
                    progress_label,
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
