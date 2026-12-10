//! Reference price of the item (`PriceTrend.vue`, `ItemQuickPrice.vue`) and the value of a
//! stack (`StackValue.vue`), from poe.ninja.

use super::Action;
use super::theme::{TEXT_MUTED, palette};
use iced::widget::{button, column, container, row, text};
use iced::{Alignment, Border, Element, Length};
use poe_parser::ParsedItem;
use poe_trade::filters::ItemFilters;
use poe_trade::prices::{
    Currency, CurrencyValue, Forecast, PriceDb, auto_currency, delta_from_graph, details_id,
    display_rounding, is_valuable_basetype,
};

/// The price of `count` items: chaos for a Divine Orb, else the best currency.
fn price_of(item: &ParsedItem, chaos: f64, rate: Option<f64>) -> CurrencyValue {
    if item.info.ref_name == "Divine Orb" {
        CurrencyValue {
            min: chaos,
            max: chaos,
            currency: Currency::Chaos,
        }
    } else {
        auto_currency(chaos, rate)
    }
}

/// `PriceTrend.vue`: the price, and the 7-day trend opening poe.ninja.
#[must_use]
pub fn view<'a>(
    item: &ParsedItem,
    filters: &ItemFilters,
    db: &PriceDb,
) -> Option<Element<'a, Action>> {
    let entry = db.find(&details_id(item)?)?;
    let price = price_of(item, entry.chaos, db.xchg_rate());
    let fraction = filters.stack_size.is_some();
    let mut quick = row![
        text("≈").color(TEXT_MUTED),
        text(display_rounding(price.min, fraction)).size(20),
        text(price.currency.as_str()).color(palette::GRAY_400),
    ]
    .spacing(6)
    .align_y(Alignment::Center);
    if is_valuable_basetype(item) {
        quick = quick.push(text("Base item").color(palette::GRAY_400));
    }
    let mut r = row![container(quick).center_x(Length::Fill)]
        .spacing(8)
        .align_y(Alignment::Center);
    if let Some(trend) = delta_from_graph(&entry.graph) {
        let (arrow, color) = match trend.forecast {
            Forecast::Up => ("⇈", palette::GREEN_500),
            Forecast::Down => ("⇊", palette::RED_600),
            Forecast::Const => ("±", palette::GRAY_600),
        };
        let label = column![
            row![text(arrow).color(color), text(trend.text)].spacing(4),
            text("Graph (7 days)").size(12).color(TEXT_MUTED),
        ]
        .align_x(Alignment::Center);
        r = r.push(
            button(label)
                .on_press(Action::OpenUrl(entry.url))
                .padding([2, 8])
                .style(|_, status| button::Style {
                    background: matches!(status, button::Status::Hovered)
                        .then_some(palette::GRAY_700.into()),
                    text_color: palette::GRAY_300,
                    border: Border {
                        color: palette::GRAY_700,
                        width: 1.0,
                        radius: 4.0.into(),
                    },
                    ..button::Style::default()
                }),
        );
    }
    Some(r.into())
}

/// `StackValue.vue`: what the stack in hand and a full stack are worth.
#[must_use]
pub fn stack_value<'a>(
    item: &ParsedItem,
    filters: &ItemFilters,
    db: &PriceDb,
) -> Option<Element<'a, Action>> {
    let have = filters.stack_size.as_ref()?.value;
    let one = db.find(&details_id(item)?)?.chaos;
    let rate = db.xchg_rate();
    let price = |n: f64| {
        let p = price_of(item, n * one, rate);
        format!("{} {}", display_rounding(p.min, false), p.currency.as_str())
    };
    let n = super::filters::number;
    let mut r = row![
        text(format!("You have × {} → {}", n(have), price(have))).width(Length::FillPortion(1))
    ]
    .spacing(8);
    if let Some(max) = item.stack_size.as_ref().and_then(|s| s.max) {
        r = r.push(
            text(format!("Stack × {} → {}", n(max), price(max))).width(Length::FillPortion(1)),
        );
    }
    Some(
        container(r)
            .padding(8)
            .width(Length::Fill)
            .style(|_| container::Style {
                text_color: Some(palette::GRAY_400),
                border: Border {
                    color: palette::GRAY_600,
                    width: 1.0,
                    radius: 4.0.into(),
                },
                ..container::Style::default()
            })
            .into(),
    )
}
