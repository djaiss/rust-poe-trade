//! The checked item (`CheckedItem.vue`): name and filters, then the listings or the search button.

use super::theme::TEXT_MUTED;
use super::{Action, bulk, error, filters, listing};
use crate::price_check::{CheckedItem, Search};
use iced::widget::{button, column, text};
use iced::{Element, Length};
use poe_trade::query::TradeMode;

#[must_use]
pub fn view(checked: &CheckedItem) -> Element<'_, Action> {
    let preset = checked.active();
    let mut content = column![filters::view(&preset.filters, &preset.stats)].spacing(12);
    if checked.trade_mode == TradeMode::Bulk {
        // the bulk exchange view is US2
        content =
            content.push(text("Bulk exchange items are not supported yet.").color(TEXT_MUTED));
        return content.padding(16).height(Length::Fill).into();
    }
    content = content.push(match &checked.search {
        Search::Idle => button(text("Search"))
            .on_press(Action::Search)
            .padding([4, 16])
            .into(),
        Search::Failed(message) => error::view("Trade site request failed", message, None),
        Search::Searching if checked.trade_mode == TradeMode::Bulk => {
            text("Searching…").color(TEXT_MUTED).into()
        }
        Search::Searching | Search::Results { .. } => listing::view(checked),
        Search::Bulk(results) => bulk::view(results),
    });
    content.padding(16).height(Length::Fill).into()
}
