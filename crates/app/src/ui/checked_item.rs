//! The checked item (`CheckedItem.vue`): name and filters, then the listings or the search button.

use super::theme::TEXT_MUTED;
use super::{Action, bulk, error, filters_edit, listing, price_trend};
use crate::price_check::{CheckedItem, Search};
use iced::widget::{button, column, row, text};
use iced::{Alignment, Element, Length};
use poe_trade::prices::PriceDb;
use poe_trade::query::TradeMode;

#[must_use]
pub fn view<'a>(checked: &'a CheckedItem, prices: Option<&PriceDb>) -> Element<'a, Action> {
    let preset = checked.active();
    let mut content = column![].spacing(12);
    if let Some(trend) = prices.and_then(|db| price_trend::view(&checked.item, &preset.filters, db))
    {
        content = content.push(trend);
    }
    content = content.extend([
        filters_edit::view(
            &checked.item,
            preset,
            &checked.presets.presets,
            &checked.presets.active,
            &checked.edit,
        ),
        filters_edit::online_filter(&preset.filters, checked.trade_mode),
    ]);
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
        Search::Bulk(results) => bulk::view(results, market_ratio(checked, results, prices)),
    };
    // above the results, which take the remaining height (APT shows it below)
    if let Some(stack) =
        prices.and_then(|db| price_trend::stack_value(&checked.item, &preset.filters, db))
    {
        content = content.push(stack);
    }
    content
        .push(results)
        .padding(16)
        .height(Length::Fill)
        .into()
}

/// `useMarketRatioFinder`: the poe.ninja price in the currency shown.
fn market_ratio(
    checked: &CheckedItem,
    results: &crate::price_check::BulkResults,
    prices: Option<&PriceDb>,
) -> Option<poe_trade::prices::MarketRatio> {
    let db = prices?;
    if db.league() != checked.league {
        return None;
    }
    let chaos = db
        .find(&poe_trade::prices::details_id(&checked.item)?)?
        .chaos;
    match results.selected {
        crate::price_check::Have::Chaos => {
            poe_trade::prices::market_ratio_chaos(chaos, db.xchg_rate())
        }
        crate::price_check::Have::Divine => {
            poe_trade::prices::market_ratio_divine(chaos, db.xchg_rate())
        }
    }
}
