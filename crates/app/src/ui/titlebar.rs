//! Title bar of the price check (`AppTitlebar.vue`): the league, and the close button.

use super::Action;
use super::theme::{TEXT, TITLEBAR_BG, palette};
use iced::widget::{button, container, row, text};
use iced::{Element, Length, Padding};

#[must_use]
pub fn view(title: &str) -> Element<'_, Action> {
    let close = button(text("✕").color(palette::GRAY_400))
        .on_press(Action::Close)
        .padding(Padding::from([2, 10]))
        .style(|_, status| button::Style {
            background: matches!(status, button::Status::Hovered)
                .then_some(palette::RED_600.into()),
            text_color: TEXT,
            ..button::Style::default()
        });
    container(
        row![
            text(title).color(palette::GRAY_400).width(Length::Fill),
            close
        ]
        .align_y(iced::Alignment::Center),
    )
    .padding(Padding::from([2, 8]))
    .width(Length::Fill)
    .style(|_| container::background(TITLEBAR_BG))
    .into()
}
