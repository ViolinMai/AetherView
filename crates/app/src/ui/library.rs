use crate::app::messages::{LibraryItemKind, Message};
use crate::app::AetherApp;
use crate::theme::{canvas_backdrop_style, card_style, pill_toggle_style};
use crate::ui::u_text;
use iced::widget::{
    button, column, container, horizontal_space, image as iced_image, row, scrollable, text_input,
    Column, Row,
};
use iced::{Alignment, Background, Border, Color, ContentFit, Element, Length};

const CARD_W: f32 = 176.0;
const CARD_SPACING: f32 = 14.0;

impl AetherApp {
    /// Unified Manga / CBZ / PDF / Image-Folder Library Grid with cover thumbnails & filtering.
    pub fn view_library_grid(&self) -> Element<'_, Message> {
        let p = self.palette;
        let folder_name = self
            .library_root
            .as_ref()
            .and_then(|d| d.file_name())
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "Library".into());

        let filter_lower = self.library_filter.trim().to_lowercase();
        let filtered: Vec<(usize, &crate::app::messages::LibraryEntry)> = self
            .library_items
            .iter()
            .enumerate()
            .filter(|(_, e)| {
                filter_lower.is_empty() || e.title.to_lowercase().contains(&filter_lower)
            })
            .collect();

        let header = row![
            u_text(folder_name).size(18).color(p.text_primary),
            u_text(format!("{} / {} items", filtered.len(), self.library_items.len()))
                .size(12)
                .color(p.text_muted),
            horizontal_space(),
            text_input("Filter chapters / files...", &self.library_filter)
                .on_input(Message::LibraryFilterChanged)
                .width(Length::Fixed(240.0))
                .size(12),
        ]
        .spacing(12)
        .align_y(Alignment::Center)
        .padding([12, 18]);

        let avail_w = (self.window_width - 40.0).max(CARD_W + 20.0);
        let cols = ((avail_w + CARD_SPACING) / (CARD_W + CARD_SPACING))
            .floor()
            .max(1.0) as usize;

        let mut grid = Column::new().spacing(CARD_SPACING).padding([4, 18]);

        for chunk in filtered.chunks(cols) {
            let mut r = Row::new().spacing(CARD_SPACING);
            for &(idx, entry) in chunk {
                let badge_color = match entry.kind {
                    LibraryItemKind::Cbz => p.accent,
                    LibraryItemKind::Pdf => Color::from_rgb8(248, 113, 113),
                    LibraryItemKind::ImageFolder => Color::from_rgb8(74, 222, 128),
                };

                let cover_view: Element<'_, Message> =
                    if let Some((_, _, handle)) = self.library_covers.get(&entry.path) {
                        iced_image(handle.clone())
                            .width(Length::Fill)
                            .height(Length::Fixed(206.0))
                            .content_fit(ContentFit::Contain)
                            .into()
                    } else {
                        container(u_text(entry.kind.badge()).size(16).color(p.text_muted))
                            .width(Length::Fill)
                            .height(Length::Fixed(206.0))
                            .center_x(Length::Fill)
                            .center_y(Length::Fill)
                            .style(move |_| container::Style {
                                background: Some(Background::Color(p.bg_sidebar)),
                                ..Default::default()
                            })
                            .into()
                    };

                let progress_str = entry
                    .saved_page
                    .map(|pg| format!("P.{}", pg + 1))
                    .unwrap_or_default();

                let meta_row = row![
                    container(u_text(entry.kind.badge()).size(9).color(badge_color))
                        .padding([2, 6])
                        .style(move |_| container::Style {
                            background: Some(Background::Color(Color { a: 0.14, ..badge_color })),
                            border: Border {
                                radius: 4.0.into(),
                                ..Default::default()
                            },
                            ..Default::default()
                        }),
                    horizontal_space(),
                    u_text(progress_str).size(10).color(p.text_muted),
                ]
                .align_y(Alignment::Center);

                let is_active = self.current_library_index == Some(idx);
                let title_color = if is_active {
                    p.accent_text
                } else {
                    p.text_primary
                };

                let card_body = column![
                    cover_view,
                    meta_row,
                    u_text(&entry.title)
                        .size(11)
                        .wrapping(iced::widget::text::Wrapping::None)
                        .color(title_color),
                ]
                .spacing(6);

                let card = button(card_body)
                    .width(Length::Fixed(CARD_W))
                    .padding(8)
                    .style(pill_toggle_style(p, is_active))
                    .on_press(Message::OpenLibraryItem(idx));

                r = r.push(container(card).style(card_style(p)));
            }
            grid = grid.push(r);
        }

        container(
            column![header, scrollable(grid).height(Length::Fill)]
                .width(Length::Fill)
                .height(Length::Fill),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .style(canvas_backdrop_style(p))
        .into()
    }
}
