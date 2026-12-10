//! Listings of a search (`TradeListing.vue`) and the rate limit hint (`RateLimiterState.vue`).

use super::Action;
use super::filters::number;
use super::theme::{TEXT_MUTED, palette};
use crate::price_check::{CheckedItem, Search};
use iced::widget::{Column, column, container, row, scrollable, text};
use iced::{Color, Element, Length};
use poe_parser::ItemCategory;
use poe_trade::query::results::{AccountStatus, GroupedResult};

fn status_color(status: AccountStatus) -> Color {
    match status {
        AccountStatus::Online => palette::GREEN_500,
        AccountStatus::Afk => palette::ORANGE_500,
        AccountStatus::Offline => palette::RED_600,
    }
}

#[allow(
    clippy::struct_excessive_bools,
    reason = "one flag per optional column"
)]
struct Columns {
    stock: bool,
    ilvl: bool,
    gem: bool,
    quality: bool,
}

fn listing_row(g: &GroupedResult, cols: &Columns) -> Element<'static, Action> {
    let r = &g.result;
    let mut price = row![text(format!(
        "{} {}",
        number(r.price_amount),
        r.price_currency
    ))]
    .spacing(4);
    if g.listed_times > 2 {
        price = price.push(
            container(
                text(format!("× {}", g.listed_times))
                    .color(palette::GRAY_800)
                    .size(13),
            )
            .padding([0, 4])
            .style(|_| container::background(palette::GRAY_400)),
        );
    } else if !r.has_fee && !r.has_note {
        price = price.push(text("?").color(TEXT_MUTED));
    }
    let mut line = row![price.width(Length::FillPortion(4))].spacing(8);
    if cols.stock {
        let stock = r.stack_size.map(number).unwrap_or_default();
        line = line.push(text(stock).width(Length::FillPortion(2)));
    }
    if cols.ilvl {
        line =
            line.push(text(r.item_level.clone().unwrap_or_default()).width(Length::FillPortion(1)));
    }
    if cols.gem {
        line = line.push(text(r.level.clone().unwrap_or_default()).width(Length::FillPortion(1)));
    }
    if cols.quality {
        line = line.push(
            text(r.quality.clone().unwrap_or_default())
                .color(palette::BLUE_400)
                .width(Length::FillPortion(1)),
        );
    }
    let mut listed = row![
        text("●").color(status_color(r.account_status)).size(12),
        text(r.relative_date.clone()).size(13),
    ]
    .spacing(4)
    .align_y(iced::Alignment::Center);
    if r.is_mine {
        listed = listed.push(
            container(text("You").color(palette::GRAY_800).size(13))
                .padding([0, 4])
                .style(|_| container::background(palette::GRAY_400)),
        );
    }
    line.push(listed.width(Length::FillPortion(3))).into()
}

fn header(cols: &Columns) -> Element<'static, Action> {
    let h = |s: &'static str, w: u16| {
        text(s)
            .color(TEXT_MUTED)
            .size(13)
            .width(Length::FillPortion(w))
    };
    let mut r = row![h("Price", 4)].spacing(8);
    if cols.stock {
        r = r.push(h("Stock", 2));
    }
    if cols.ilvl {
        r = r.push(h("iLvl", 1));
    }
    if cols.gem {
        r = r.push(h("Level", 1));
    }
    if cols.quality {
        r = r.push(h("Quality", 1));
    }
    r.push(h("Listed", 3)).into()
}

/// The listing table, or where the search is at.
#[must_use]
pub fn view(checked: &CheckedItem) -> Element<'_, Action> {
    let filters = &checked.active().filters;
    let item = &checked.item;
    let gem = item.category == Some(ItemCategory::Gem);
    let cols = Columns {
        stock: item.stack_size.is_some(),
        ilvl: filters.item_level.is_some(),
        gem,
        quality: filters.quality.is_some() || gem,
    };
    let matched = match &checked.search {
        Search::Results { result, .. } => {
            format!(
                "Matched: {}{}",
                result.total,
                if result.inexact { "+" } else { "" }
            )
        }
        _ => "Matched: ...".to_owned(),
    };
    let mut rows = Column::new().spacing(2);
    for g in checked.grouped() {
        rows = rows.push(listing_row(&g, &cols));
    }
    let fetching = matches!(
        checked.search,
        Search::Searching | Search::Results { fetching: true, .. }
    );
    if fetching {
        rows = rows.push(text("…").color(TEXT_MUTED));
    }
    if let Search::Results {
        result,
        fetching: false,
        ..
    } = &checked.search
        && result.total == 0
    {
        rows = rows.push(text("No listings found.").color(TEXT_MUTED));
        rows = rows.push(
            iced::widget::button(text("Open on the trade site").size(13))
                .on_press(Action::OpenTradeSite)
                .padding([2, 8]),
        );
    }
    column![
        text(matched).color(TEXT_MUTED),
        header(&cols),
        scrollable(rows).height(Length::Fill),
    ]
    .spacing(4)
    .height(Length::Fill)
    .into()
}
