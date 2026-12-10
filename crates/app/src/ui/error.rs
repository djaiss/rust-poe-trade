//! Error box (`UiErrorBox.vue`): a red title, the help, optionally the raw item text.

use super::Action;
use super::theme::{TITLEBAR_BG, palette};
use iced::widget::{column, container, scrollable, text};
use iced::{Element, Length};

#[must_use]
pub fn view<'a>(title: &'a str, help: &'a str, raw: Option<&'a str>) -> Element<'a, Action> {
    let mut content = column![
        container(column![text(title).color(palette::RED_400), text(help)].spacing(4))
            .padding(12)
            .width(Length::Fill)
            .style(|_| container::background(TITLEBAR_BG))
    ]
    .spacing(12);
    if let Some(raw) = raw {
        content = content.push(
            container(scrollable(text(raw).size(12).font(iced::Font::MONOSPACE)))
                .padding(8)
                .width(Length::Fill)
                .style(|_| container::background(TITLEBAR_BG)),
        );
    }
    content.padding(16).into()
}
