//! Bulk exchange offers (`TradeBulk.vue`): one tab per currency, then the offers sorted by price.

use super::Action;
use super::filters::number_dp;
use super::theme::{TEXT_MUTED, palette};
use crate::price_check::{BulkResults, Have};
use iced::widget::{Column, button, column, container, row, scrollable, text};
use iced::{Element, Length};
use poe_trade::prices::MarketRatio;
use poe_trade::query::bulk::BulkOffer;
use poe_trade::query::results::AccountStatus;

fn tab(results: &BulkResults, have: Have, label: &'static str) -> Element<'static, Action> {
    let total = results
        .get(have)
        .map_or_else(|| "?".to_owned(), |s| s.total.to_string());
    let selected = results.selected == have;
    button(text(format!("{label} {total}")).size(13))
        .on_press(Action::SelectHave(have))
        .padding([1, 6])
        .style(move |theme, status| {
            let mut style = button::primary(theme, status);
            if !selected {
                style.background = None;
                style.text_color = palette::GRAY_400;
            }
            style
        })
        .into()
}

fn status_color(status: AccountStatus) -> iced::Color {
    match status {
        AccountStatus::Online => palette::GREEN_500,
        AccountStatus::Afk => palette::ORANGE_500,
        AccountStatus::Offline => palette::RED_600,
    }
}

fn market_row(m: MarketRatio) -> Element<'static, Action> {
    container(
        row![
            text(number_dp(m.ratio(), 4)).width(Length::FillPortion(3)),
            text(format!(
                "{} / {}",
                number_dp(m.exchange_amount, 1),
                number_dp(m.item_amount, 1)
            ))
            .width(Length::FillPortion(3)),
            text("Market ratio")
                .color(palette::GRAY_400)
                .width(Length::FillPortion(7)),
        ]
        .spacing(6),
    )
    .style(|_| container::background(palette::GRAY_700))
    .into()
}

fn offer_row(o: &BulkOffer) -> Element<'static, Action> {
    let mut fulfill = row![].spacing(2);
    if o.stock < o.item_amount {
        fulfill = fulfill.push(text("!").color(TEXT_MUTED));
    }
    fulfill = fulfill.push(text(number_dp(o.fulfill(), 0)));
    let mut listed = row![
        text("●").color(status_color(o.account_status)).size(12),
        text(o.relative_date.clone()).size(13),
    ]
    .spacing(4)
    .align_y(iced::Alignment::Center);
    if o.is_mine {
        listed = listed.push(
            container(text("You").color(palette::GRAY_800).size(13))
                .padding([0, 4])
                .style(|_| container::background(palette::GRAY_400)),
        );
    }
    row![
        text(number_dp(o.ratio(), 4)).width(Length::FillPortion(3)),
        text(format!(
            "{} / {}",
            number_dp(o.exchange_amount, 1),
            number_dp(o.item_amount, 1)
        ))
        .width(Length::FillPortion(3)),
        text(number_dp(o.stock, 0)).width(Length::FillPortion(2)),
        fulfill.width(Length::FillPortion(2)),
        listed.width(Length::FillPortion(3)),
    ]
    .spacing(6)
    .into()
}

/// The offers of the selected currency.
#[must_use]
pub fn view(results: &BulkResults, market: Option<MarketRatio>) -> Element<'_, Action> {
    let h = |s: String, w: u16| {
        text(s)
            .color(TEXT_MUTED)
            .size(13)
            .width(Length::FillPortion(w))
    };
    let unit = match results.selected {
        Have::Chaos => "chaos",
        Have::Divine => "div",
    };
    let header = row![
        h("Price".into(), 3),
        h(format!("{unit} / bulk"), 3),
        h("Stock".into(), 2),
        h("Fulfill".into(), 2),
        h("Listed".into(), 3),
    ]
    .spacing(6);
    let mut rows = Column::new().spacing(2);
    match results.get(results.selected) {
        Some(search) if search.listed.is_empty() && market.is_none() => {
            rows = rows.push(text("No listings found.").color(TEXT_MUTED));
            rows = rows.push(
                button(text("Open on the trade site").size(13))
                    .on_press(Action::OpenTradeSite)
                    .padding([2, 8]),
            );
        }
        Some(search) => {
            // `mergeWithMarketRatio`: the reference price among the first 19 offers
            let shown = &search.listed[..search.listed.len().min(19)];
            let at = market.map(|m| {
                shown
                    .iter()
                    .position(|o| o.ratio() >= m.ratio())
                    .unwrap_or(shown.len())
            });
            let list = if market.is_some() {
                shown
            } else {
                &search.listed[..]
            };
            for (i, offer) in list.iter().enumerate() {
                if at == Some(i)
                    && let Some(m) = market
                {
                    rows = rows.push(market_row(m));
                }
                rows = rows.push(offer_row(offer));
            }
            if at == Some(list.len())
                && let Some(m) = market
            {
                rows = rows.push(market_row(m));
            }
        }
        None => rows = rows.push(text("…").color(TEXT_MUTED)),
    }
    column![
        text("This item is available on the Currency Exchange Market")
            .color(palette::GRAY_400)
            .size(13),
        row![
            text("Matched:").color(TEXT_MUTED),
            tab(results, Have::Chaos, "chaos"),
            tab(results, Have::Divine, "div"),
        ]
        .spacing(6)
        .align_y(iced::Alignment::Center),
        header,
        scrollable(rows).height(Length::Fill),
    ]
    .spacing(4)
    .height(Length::Fill)
    .into()
}
