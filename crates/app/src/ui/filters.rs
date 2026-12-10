//! Item name and filters, read only (`FilterName.vue`, `FiltersBlock.vue`, `FilterModifier.vue`).
//! Editing them is US3.

use super::Action;
use super::theme::{TEXT, TEXT_MUTED, TITLEBAR_BG, palette};
use iced::widget::{Column, column, container, row, text};
use iced::{Element, Length, Padding};
use poe_trade::categories::category_trade_id;
use poe_trade::filters::{FilterOrGroup, GroupKind, ItemFilters, SearchFilter, StatFilter};

/// A number as JavaScript prints it, at most 2 decimals.
#[must_use]
pub fn number(v: f64) -> String {
    number_dp(v, 2)
}

/// `Number(v.toFixed(dp))` as JavaScript prints it: no trailing zeros.
#[must_use]
pub fn number_dp(v: f64, dp: usize) -> String {
    let s = format!("{v:.dp$}");
    let s = if s.contains('.') {
        s.trim_end_matches('0').trim_end_matches('.')
    } else {
        &s
    };
    if s == "-0" {
        "0".to_owned()
    } else {
        s.to_owned()
    }
}

/// `searchRelaxed` when enabled, else `searchExact`.
#[must_use]
pub fn active_search(filters: &ItemFilters) -> &SearchFilter {
    match &filters.search_relaxed {
        Some(relaxed) if relaxed.disabled != Some(true) => relaxed,
        _ => &filters.search_exact,
    }
}

/// `FilterName.vue`'s label.
#[must_use]
pub fn label(filters: &ItemFilters) -> String {
    let search = active_search(filters);
    if let Some(name) = search.name.as_deref().filter(|n| !n.is_empty()) {
        return name.to_owned();
    }
    if let Some(base) = search.base_type.as_deref().filter(|n| !n.is_empty()) {
        return base.to_owned();
    }
    if let Some(category) = search.category {
        let id = category_trade_id(category).unwrap_or("?");
        return format!("Category: {id}");
    }
    "??? Report if you see this text".to_owned()
}

/// `FilterName.vue`: the searched name and the corruption.
#[must_use]
pub fn name_row(filters: &ItemFilters) -> Element<'_, Action> {
    let mut r = row![
        container(text(label(filters)))
            .padding(Padding::from([0, 8]))
            .style(|_| container::Style {
                border: iced::Border {
                    color: palette::GRAY_500,
                    width: 1.0,
                    radius: 4.0.into(),
                },
                ..container::Style::default()
            })
    ]
    .spacing(8)
    .align_y(iced::Alignment::Center);
    if let Some(c) = &filters.corrupted {
        r = r.push(if !c.value {
            text("Not Corrupted").color(palette::GRAY_600)
        } else if c.twice {
            text("Twice Corrupted").color(palette::RED_500)
        } else {
            text("Corrupted").color(palette::RED_500)
        });
    }
    r.into()
}

/// The text of a stat with `#` replaced by the item's value.
#[must_use]
pub fn stat_text(stat: &StatFilter) -> String {
    match &stat.roll {
        Some(roll) => stat.text.replacen('#', &number(roll.value), 1),
        None => stat.text.clone(),
    }
}

fn stat_row(stat: &StatFilter) -> Element<'_, Action> {
    let enabled = !stat.disabled;
    let color = if enabled { TEXT } else { TEXT_MUTED };
    let mark = if enabled { "■" } else { "□" };
    let mut r = row![
        text(mark).color(if enabled {
            palette::GRAY_300
        } else {
            palette::GRAY_600
        }),
        text(stat_text(stat)).color(color).width(Length::Fill),
    ]
    .spacing(6);
    if let Some(roll) = &stat.roll {
        let bounds = match (roll.min, roll.max) {
            (Some(min), Some(max)) => format!("{} – {}", number(min), number(max)),
            (Some(min), None) => number(min),
            (None, Some(max)) => format!("≤ {}", number(max)),
            (None, None) => String::new(),
        };
        r = r.push(text(bounds).color(color));
    }
    r.into()
}

/// `FiltersBlock.vue`, read only: the name, then the visible stats.
#[must_use]
pub fn view<'a>(filters: &'a ItemFilters, stats: &'a [FilterOrGroup]) -> Element<'a, Action> {
    let mut list = Column::new().spacing(2);
    let mut hidden = 0;
    let mut enabled = 0;
    let mut total = 0;
    for entry in stats {
        match entry {
            FilterOrGroup::Filter(stat) => {
                total += 1;
                enabled += usize::from(!stat.disabled);
                if stat.hidden.is_some() && stat.disabled {
                    hidden += 1;
                    continue;
                }
                list = list.push(stat_row(stat));
            }
            FilterOrGroup::Group(group) => {
                total += 1;
                enabled += usize::from(!group.meta.disabled);
                let title = match group.group {
                    GroupKind::Not => "None of".to_owned(),
                    GroupKind::One => "One of".to_owned(),
                    GroupKind::Mercenary => stat_text(&group.meta),
                };
                let mut inner = column![text(title).color(palette::GRAY_400)].spacing(2);
                for stat in &group.stats {
                    inner = inner.push(stat_row(stat));
                }
                list = list.push(container(inner).padding(Padding::from([2, 0]).left(12)));
            }
        }
    }
    let summary = if enabled == 0 {
        "Stats ignored".to_owned()
    } else {
        format!("{enabled} of {total}, stats")
    };
    let mut footer = row![text(summary).color(TEXT_MUTED).size(13)].spacing(12);
    if hidden > 0 {
        footer = footer.push(text(format!("Hidden: {hidden}")).color(TEXT_MUTED).size(13));
    }
    column![
        name_row(filters),
        container(column![list, footer].spacing(6))
            .padding(8)
            .width(Length::Fill)
            .style(|_| container::background(TITLEBAR_BG)),
    ]
    .spacing(8)
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_like_javascript() {
        assert_eq!(number(75.0), "75");
        assert_eq!(number(1.5), "1.5");
        assert_eq!(number(0.333), "0.33");
        assert_eq!(number(-3.0), "-3");
        assert_eq!(number_dp(0.123_456, 4), "0.1235");
        assert_eq!(number_dp(12.0, 1), "12");
    }
}
