//! Filters the player can change (`FiltersBlock.vue`, `FilterBtnNumeric.vue`,
//! `FilterBtnLogical.vue`, `FilterModifier.vue`, `FilterGroup.vue`, `OnlineFilterCore.vue`).

use super::Action;
use super::filters::{active_search, name_row, stat_text};
use super::theme::{TEXT, TEXT_MUTED, TITLEBAR_BG, palette};
use crate::edit::{Bound, Edit, EditState, InputKey, ItemFilter, StatPath};
use iced::widget::{Column, Row, button, column, container, pick_list, row, text, text_input};
use iced::{Alignment, Border, Element, Length, Padding};
use poe_parser::ParsedItem;
use poe_parser::item::ItemCategory;
use poe_trade::filters::{
    FilterOrGroup, FilterPreset, FilterTag, FilterTagExtra, GroupKind, ItemFilters, StatFilter,
};
use poe_trade::query::TradeMode;

const INPUT_WIDTH: f32 = 52.0;

fn edit(e: Edit) -> Action {
    Action::Edit(e)
}

/// A filter button: bright when active.
fn chip<'a>(label: String, active: bool, on_press: Action) -> Element<'a, Action> {
    button(text(label).size(14))
        .on_press(on_press)
        .padding([2, 8])
        .style(move |_, status| {
            let hovered = matches!(status, button::Status::Hovered);
            button::Style {
                background: Some(
                    if active {
                        palette::GRAY_700
                    } else if hovered {
                        palette::GRAY_800
                    } else {
                        TITLEBAR_BG
                    }
                    .into(),
                ),
                text_color: if active { TEXT } else { TEXT_MUTED },
                border: Border {
                    color: palette::GRAY_700,
                    width: 1.0,
                    radius: 4.0.into(),
                },
                ..button::Style::default()
            }
        })
        .into()
}

fn field<'a>(
    value: &str,
    placeholder: &str,
    on_input: impl Fn(String) -> Action + 'a,
) -> Element<'a, Action> {
    text_input(placeholder, value)
        .on_input(on_input)
        .size(14)
        .padding([1, 4])
        .width(Length::Fixed(INPUT_WIDTH))
        .into()
}

/// `FilterBtnNumeric.vue`: the name toggles the filter, the fields set its range.
fn numeric<'a>(
    filters: &ItemFilters,
    edits: &EditState,
    which: ItemFilter,
    name: &str,
) -> Option<Element<'a, Action>> {
    let filter = which.numeric(filters)?;
    let mut r = row![chip(
        name.to_owned(),
        !filter.disabled,
        edit(Edit::ToggleItem(which))
    )]
    .spacing(2)
    .align_y(Alignment::Center);
    r = r.push(field(
        &edits.input(InputKey::Item(which, Bound::Min), Some(filter.value)),
        "",
        move |s| edit(Edit::ItemBound(which, Bound::Min, s)),
    ));
    if which == ItemFilter::ItemLevel || filter.max.is_some() {
        r = r.push(text("–").color(TEXT_MUTED));
        r = r.push(field(
            &edits.input(InputKey::Item(which, Bound::Max), filter.max),
            "…",
            move |s| edit(Edit::ItemBound(which, Bound::Max, s)),
        ));
    }
    Some(r.into())
}

fn logical<'a>(label: impl Into<String>, disabled: bool, which: ItemFilter) -> Element<'a, Action> {
    chip(label.into(), !disabled, edit(Edit::ToggleItem(which)))
}

/// The buttons above the stats, in the order of `FiltersBlock.vue`.
fn item_buttons<'a>(
    filters: &ItemFilters,
    edits: &EditState,
    stats: &[FilterOrGroup],
) -> Element<'a, Action> {
    let mut items: Vec<Element<'a, Action>> = Vec::new();
    if let Some(sub) = active_search(filters).sub.as_deref() {
        let label = sub
            .name
            .clone()
            .or_else(|| sub.base_type.clone())
            .unwrap_or_default();
        items.push(logical(
            label,
            sub.disabled == Some(true),
            ItemFilter::SearchSub,
        ));
    }
    for (which, name) in ItemFilter::NUMERIC {
        items.extend(numeric(filters, edits, which, name));
    }
    if let Some(f) = &filters.not_catalysed {
        items.push(logical(
            "Not Catalysed",
            f.disabled,
            ItemFilter::NotCatalysed,
        ));
    }
    for (i, influence) in filters.influences.iter().flatten().enumerate() {
        let label = serde_json::to_value(influence.value)
            .ok()
            .and_then(|v| v.as_str().map(str::to_owned))
            .unwrap_or_default();
        items.push(logical(label, influence.disabled, ItemFilter::Influence(i)));
    }
    if let Some(r) = filters.rarity.as_ref().filter(|r| r.value == "magic") {
        items.push(logical("Magic", r.disabled, ItemFilter::Rarity));
    }
    if let Some(f) = &filters.unidentified {
        items.push(logical(
            "Unidentified",
            f.disabled,
            ItemFilter::Unidentified,
        ));
    }
    if let Some(f) = &filters.veiled {
        items.push(logical("Veiled", f.disabled, ItemFilter::Veiled));
    }
    if let Some(f) = &filters.foil {
        items.push(logical("Foil Unique", f.disabled, ItemFilter::Foil));
    }
    // mirrored and split are always shown active, their text says which way they search
    if let Some(f) = filters.mirrored.as_ref().filter(|f| !f.hidden) {
        let label = if f.disabled {
            "Not Mirrored"
        } else {
            "Mirrored"
        };
        items.push(chip(
            label.into(),
            true,
            edit(Edit::ToggleItem(ItemFilter::Mirrored)),
        ));
    }
    if let Some(f) = filters.split.as_ref().filter(|f| !f.hidden) {
        let label = if f.disabled { "Not Split" } else { "Split" };
        items.push(chip(
            label.into(),
            true,
            edit(Edit::ToggleItem(ItemFilter::Split)),
        ));
    }
    if !stats.is_empty() {
        let selected = stats
            .iter()
            .filter(|s| match s {
                FilterOrGroup::Filter(f) => !f.disabled,
                FilterOrGroup::Group(g) => !g.meta.disabled,
            })
            .count();
        let label = if selected > 0 {
            format!("{selected} of {}, stats", stats.len())
        } else {
            "Stats ignored".to_owned()
        };
        items.push(chip(
            label,
            selected > 0,
            edit(Edit::CollapseStats(!edits.stats_collapsed)),
        ));
    }
    Row::with_children(items)
        .spacing(6)
        .align_y(Alignment::Center)
        .wrap()
        .vertical_spacing(6)
        .into()
}

fn preset_label(id: &str) -> &str {
    match id {
        "filters.preset_pseudo" => "Pseudo",
        "filters.preset_exact" => "Exact",
        "filters.preset_base_item" => "Base item",
        "filters.preset_bulk" => "Bulk",
        other => other,
    }
}

fn presets_row<'a>(presets: &'a [FilterPreset], active: &str) -> Option<Element<'a, Action>> {
    if presets.len() < 2 {
        return None;
    }
    let tabs = presets.iter().map(|p| {
        chip(
            preset_label(&p.id).to_owned(),
            p.id == active,
            edit(Edit::Preset(p.id.clone())),
        )
    });
    Some(Row::with_children(tabs).spacing(2).into())
}

/// `FilterModifier.vue`: checkbox, text, min and max.
fn stat_row<'a>(
    item: &ParsedItem,
    stat: &StatFilter,
    path: StatPath,
    edits: &EditState,
) -> Element<'a, Action> {
    let enabled = !stat.disabled;
    let color = if enabled { TEXT } else { TEXT_MUTED };
    let mark = if enabled { "■" } else { "□" };
    let mut label = row![].spacing(6);
    if stat.not {
        label = label.push(text("not").size(12).color(palette::RED_500));
    }
    label = label.push(text(stat_text(stat)).color(color));
    let toggle = button(
        row![
            text(mark).color(if enabled {
                palette::GRAY_300
            } else {
                palette::GRAY_600
            }),
            label
        ]
        .spacing(6),
    )
    .on_press(edit(Edit::ToggleStat(path)))
    .padding(0)
    .width(Length::Fill)
    .style(|_, _| button::Style::default());
    let mut r = row![toggle].spacing(4).align_y(Alignment::Center);
    for (tier, color) in tier_tags(item, stat) {
        r = r.push(text(tier).size(12).color(color));
    }
    if let (Some(options), Some(current)) = (roll_options(stat), stat.option.as_ref()) {
        for &(label, value) in options {
            #[allow(clippy::float_cmp, reason = "options are small integers")]
            let checked = current.value == value && enabled;
            r = r.push(chip(
                label.into(),
                checked,
                edit(Edit::StatOption(path, value)),
            ));
        }
        return r.into();
    }
    if let Some(roll) = stat.roll.as_ref().filter(|_| stat.oils.is_none()) {
        r = r.push(field(
            &edits.input(InputKey::Stat(path, Bound::Min), roll.min),
            "min",
            move |s| edit(Edit::StatBound(path, Bound::Min, s)),
        ));
        r = r.push(field(
            &edits.input(InputKey::Stat(path, Bound::Max), roll.max),
            "max",
            move |s| edit(Edit::StatBound(path, Bound::Max, s)),
        ));
    }
    r.into()
}

/// `rollOptions` of `FilterModifier.vue`.
fn roll_options(stat: &StatFilter) -> Option<&'static [(&'static str, f64)]> {
    stat.option.as_ref()?;
    if stat.tag == FilterTag::Extra(FilterTagExtra::MercenarySupport) {
        // `SearchMode.Required`, `SearchMode.Optional`
        return Some(&[("Req", 1.0), ("N-1", 0.0)]);
    }
    if stat
        .trade_id
        .as_ref()
        .and_then(|ids| ids.first())
        .map(String::as_str)
        == Some("item.has_empty_modifier")
    {
        return Some(&[("Any", 0.0), ("Prefix", 1.0), ("Suffix", 2.0)]);
    }
    None
}

/// `FilterModifierTiers.vue`: "Tier 1" in white, "Tier 2" in gray, others in orange.
fn tier_tags(item: &ParsedItem, stat: &StatFilter) -> Vec<(String, iced::Color)> {
    let mut out: Vec<(f64, String, iced::Color)> = Vec::new();
    if let Some(merc) = &stat.mercenary
        && let Some(tier) = merc.tier
    {
        #[allow(clippy::float_cmp, reason = "tiers are small integers")]
        let (label, color) = if tier == 4.0 {
            ("Unique".to_owned(), palette::YELLOW_400)
        } else if tier == 3.0 {
            (format!("Tier {tier}"), TEXT)
        } else if merc.max_tier == Some(true) {
            (format!("Tier {tier}"), palette::GRAY_400)
        } else {
            (format!("Tier {tier}"), palette::ORANGE_400)
        };
        out.push((tier, label, color));
    }
    let main_tag = stat.tag == FilterTag::EXPLICIT
        || stat.tag == FilterTag::PSEUDO
        || stat.tag == FilterTag::PROPERTY;
    let jewel = matches!(
        item.category,
        Some(
            ItemCategory::Jewel
                | ItemCategory::ClusterJewel
                | ItemCategory::MemoryLine
                | ItemCategory::Idol
        )
    );
    for source in &stat.sources {
        let Some(tier) = source.modifier.info.tier else {
            continue;
        };
        if main_tag && !jewel {
            #[allow(clippy::float_cmp, reason = "tiers are small integers")]
            if tier == 1.0 {
                out.push((tier, format!("Tier {tier}"), TEXT));
            } else if tier == 2.0 {
                out.push((tier, format!("Tier {tier}"), palette::GRAY_400));
            }
        } else if tier >= 2.0 {
            out.push((tier, format!("Tier {tier}"), palette::ORANGE_400));
        }
    }
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out.into_iter()
        .map(|(_, label, color)| (label, color))
        .collect()
}

/// `UnknownModifier.vue`.
fn unknown_row<'a>(text_: &str, kind: &str) -> Element<'a, Action> {
    column![
        row![
            text("⚠").color(palette::ORANGE_400),
            text(text_.to_owned()).color(TEXT)
        ]
        .spacing(6),
        row![
            text(format!("{kind} — ")).size(12).color(palette::GRAY_600),
            text("Not recognized modifier")
                .size(12)
                .color(palette::ORANGE_400)
        ]
    ]
    .spacing(1)
    .into()
}

fn stats_list<'a>(
    item: &ParsedItem,
    stats: &[FilterOrGroup],
    edits: &EditState,
) -> Element<'a, Action> {
    let mut list = Column::new().spacing(3);
    let mut shown = 0;
    for (index, entry) in stats.iter().enumerate() {
        let hidden = match entry {
            FilterOrGroup::Filter(f) => f.hidden.is_some(),
            FilterOrGroup::Group(g) => g.meta.hidden.is_some(),
        };
        if hidden != edits.show_hidden {
            continue;
        }
        shown += 1;
        let path = StatPath {
            index,
            member: None,
        };
        match entry {
            FilterOrGroup::Filter(stat) => list = list.push(stat_row(item, stat, path, edits)),
            FilterOrGroup::Group(group) => {
                let title = match group.group {
                    GroupKind::Not => "None of".to_owned(),
                    GroupKind::One => "One of".to_owned(),
                    GroupKind::Mercenary => stat_text(&group.meta),
                };
                let mut meta = group.meta.clone();
                meta.text = title;
                meta.roll = None;
                let mut inner = column![stat_row(item, &meta, path, edits)].spacing(3);
                if !group.meta.disabled {
                    for (i, stat) in group.stats.iter().enumerate() {
                        let member = StatPath {
                            index,
                            member: Some(i),
                        };
                        inner = inner.push(stat_row(item, stat, member, edits));
                    }
                }
                list = list.push(container(inner).padding(Padding::from([2, 0])));
            }
        }
    }
    if !edits.show_hidden {
        for unknown in &item.unknown_modifiers {
            shown += 1;
            let kind = serde_json::to_value(unknown.mod_type)
                .ok()
                .and_then(|v| v.as_str().map(str::to_owned))
                .unwrap_or_default();
            list = list.push(unknown_row(&unknown.text, &kind));
        }
    }
    if shown == 0 {
        list = list.push(text("No relevant stats were found").color(TEXT_MUTED));
    }
    list.into()
}

/// `FiltersBlock.vue`, editable.
#[must_use]
pub fn view<'a>(
    item: &ParsedItem,
    preset: &'a FilterPreset,
    presets: &'a [FilterPreset],
    active: &str,
    edits: &EditState,
) -> Element<'a, Action> {
    let filters = &preset.filters;
    let stats = &preset.stats;
    let mut block = column![name_row(filters), item_buttons(filters, edits, stats)].spacing(8);
    if !edits.stats_collapsed && (!stats.is_empty() || presets.len() > 1) {
        if let Some(tabs) = presets_row(presets, active) {
            block = block.push(tabs);
        }
        let mut footer = row![
            button(text("Collapse").size(13))
                .on_press(edit(Edit::CollapseStats(true)))
                .padding([1, 8])
                .style(button::secondary)
        ]
        .spacing(12)
        .align_y(Alignment::Center);
        let any_hidden = stats.iter().any(|s| match s {
            FilterOrGroup::Filter(f) => f.hidden.is_some(),
            FilterOrGroup::Group(g) => g.meta.hidden.is_some(),
        });
        if any_hidden {
            footer = footer.push(chip(
                "Hidden".into(),
                edits.show_hidden,
                edit(Edit::ShowHidden(!edits.show_hidden)),
            ));
        }
        block = block.push(
            container(column![stats_list(item, stats, edits), footer].spacing(6))
                .padding(8)
                .width(Length::Fill)
                .style(|_| container::background(TITLEBAR_BG)),
        );
    }
    block.into()
}

/// A choice of `OnlineFilterCore.vue`.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Choice {
    label: &'static str,
    value: Option<&'static str>,
}

impl std::fmt::Display for Choice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.label)
    }
}

const LISTED: [Choice; 7] = [
    Choice {
        label: "Listed: Any Time",
        value: None,
    },
    Choice {
        label: "1 Day Ago",
        value: Some("1day"),
    },
    Choice {
        label: "3 Days Ago",
        value: Some("3days"),
    },
    Choice {
        label: "1 Week Ago",
        value: Some("1week"),
    },
    Choice {
        label: "2 Weeks Ago",
        value: Some("2weeks"),
    },
    Choice {
        label: "1 Month Ago",
        value: Some("1month"),
    },
    Choice {
        label: "2 Months Ago",
        value: Some("2months"),
    },
];

const CURRENCY: [Choice; 4] = [
    Choice {
        label: "Any Currency",
        value: None,
    },
    Choice {
        label: "Chaos Orb",
        value: Some("chaos"),
    },
    Choice {
        label: "Divine Orb",
        value: Some("divine"),
    },
    Choice {
        label: "Both Orbs",
        value: Some("chaos_divine"),
    },
];

fn selected(choices: &[Choice], value: Option<&str>) -> Option<Choice> {
    choices.iter().find(|c| c.value == value).cloned()
}

/// `OnlineFilterCore.vue`: who sells, since when, for which currency.
#[must_use]
pub fn online_filter<'a>(filters: &ItemFilters, mode: TradeMode) -> Element<'a, Action> {
    let trade = &filters.trade;
    let mut r = row![chip(
        "Offline & Online".into(),
        trade.offline,
        edit(Edit::Offline(!trade.offline))
    )]
    .spacing(6)
    .align_y(Alignment::Center);
    if !trade.offline {
        r = r.push(match mode {
            TradeMode::Bulk => chip(
                "In League".into(),
                trade.online_in_league,
                edit(Edit::OnlineInLeague(!trade.online_in_league)),
            ),
            TradeMode::Trade => chip(
                "Merchant Only".into(),
                trade.merchant_only,
                edit(Edit::MerchantOnly(!trade.merchant_only)),
            ),
        });
    }
    if mode == TradeMode::Trade {
        r = r.push(
            pick_list(
                LISTED,
                selected(&LISTED, trade.listed.as_deref()),
                |c: Choice| edit(Edit::Listed(c.value.map(str::to_owned))),
            )
            .text_size(13)
            .padding([1, 6]),
        );
        r = r.push(
            pick_list(
                CURRENCY,
                selected(&CURRENCY, trade.currency.as_deref()),
                |c: Choice| edit(Edit::Currency(c.value.map(str::to_owned))),
            )
            .text_size(13)
            .padding([1, 6]),
        );
    }
    r.wrap().vertical_spacing(4).into()
}
