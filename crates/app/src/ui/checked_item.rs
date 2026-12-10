//! The checked item (`CheckedItem.vue`): name and filters, then the listings or the search button.

use super::theme::TEXT_MUTED;
use super::{Action, bulk, error, filters_edit, listing};
use crate::price_check::{CheckedItem, Search};
use iced::widget::{button, column, row, text};
use iced::{Alignment, Element, Length};
use poe_trade::query::TradeMode;

#[must_use]
pub fn view(checked: &CheckedItem) -> Element<'_, Action> {
    let preset = checked.active();
    let content = column![
        filters_edit::view(
            preset,
            &checked.presets.presets,
            &checked.presets.active,
            &checked.edit
        ),
        filters_edit::online_filter(&preset.filters, checked.trade_mode),
    ]
    .spacing(12);
    let results: Element<'_, Action> = match &checked.search {
        // `!doSearch`: the Search button and the link to the trade site
        Search::Idle => row![
            button(text("Search"))
                .on_press(Action::Search)
                .padding([4, 16]),
            button(text("Trade ↗").size(14))
                .on_press(Action::OpenTradeSite)
                .padding([4, 8])
                .style(button::secondary),
        ]
        .spacing(12)
        .align_y(Alignment::Center)
        .into(),
        Search::Failed(message) => error::view("Trade site request failed", message, None),
        Search::Searching if checked.trade_mode == TradeMode::Bulk => {
            text("Searching…").color(TEXT_MUTED).into()
        }
        Search::Searching | Search::Results { .. } => listing::view(checked),
        Search::Bulk(results) => bulk::view(results),
    };
    content
        .push(results)
        .padding(16)
        .height(Length::Fill)
        .into()
}
