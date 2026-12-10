//! Filter presets, port of `renderer/src/web/price-check/filters/create-presets.ts`.

use super::item_filters::{CreateOptions, create_filters};
use super::pseudo::mercenary::create_mercenary_filters;
use super::stat_filters::{ExactMode, create_exact_stat_filters, init_ui_mod_filters};
use super::types::{CollapseListings, FilterOrGroup, FilterPreset};
use poe_parser::modifiers::{ModifierType, sum_stats_by_mod_type};
use poe_parser::{ItemCategory as C, ItemRarity, ParsedItem, Thrown, js};
use serde::Serialize;

const ROMAN_NUMERALS: &[&str] = &["I", "II", "III", "IV", "V"];

/// `CreatePresetsOptions`.
#[derive(Debug, Clone, PartialEq)]
#[allow(clippy::struct_excessive_bools, reason = "mirrors APT's options")]
pub struct PresetOptions {
    pub league: String,
    pub merchant_only: bool,
    pub currency: Option<String>,
    pub collapse_listings: CollapseListings,
    pub activate_stock_filter: bool,
    pub use_en: bool,
    pub search_stat_range: f64,
}

impl PresetOptions {
    fn filters(&self, exact: bool) -> CreateOptions {
        CreateOptions {
            league: self.league.clone(),
            merchant_only: self.merchant_only,
            currency: self.currency.clone(),
            collapse_listings: self.collapse_listings,
            activate_stock_filter: self.activate_stock_filter,
            exact,
            use_en: self.use_en,
        }
    }
}

/// The presets of an item and the one active at first.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Presets {
    pub presets: Vec<FilterPreset>,
    pub active: String,
}

impl Presets {
    /// The active preset.
    #[must_use]
    pub fn active(&self) -> Option<&FilterPreset> {
        self.presets.iter().find(|p| p.id == self.active)
    }
}

fn filters_only(stats: Vec<super::types::StatFilter>) -> Vec<FilterOrGroup> {
    stats.into_iter().map(FilterOrGroup::Filter).collect()
}

fn single(id: &str, preset: FilterPreset) -> Presets {
    Presets {
        active: id.to_owned(),
        presets: vec![preset],
    }
}

/// `createPresets`.
///
/// # Errors
///
/// Where APT's code would throw (the price check then shows an error).
#[allow(
    clippy::too_many_lines,
    reason = "straight port of APT's createPresets"
)]
pub fn create_presets(item: &ParsedItem, opts: &PresetOptions) -> Result<Presets, Thrown> {
    let range = opts.search_stat_range;
    let exact = |stats_by_type: &[_], mode| -> Result<FilterPreset, Thrown> {
        Ok(FilterPreset {
            id: String::new(),
            filters: create_filters(item, &opts.filters(true)),
            stats: filters_only(create_exact_stat_filters(item, stats_by_type, range, mode)?),
        })
    };
    let with_id = |id: &str, preset: FilterPreset| FilterPreset {
        id: id.to_owned(),
        ..preset
    };

    if item.info.ref_name == "Expedition Logbook" {
        let areas = item
            .logbook_area_mods
            .as_ref()
            .ok_or(Thrown("logbook without areas"))?;
        let presets = areas
            .iter()
            .enumerate()
            .map(|(idx, area)| {
                let id = ROMAN_NUMERALS.get(idx).copied().unwrap_or_default();
                Ok(with_id(
                    id,
                    exact(&sum_stats_by_mod_type(area), ExactMode::Default)?,
                ))
            })
            .collect::<Result<_, Thrown>>()?;
        return Ok(Presets {
            active: ROMAN_NUMERALS[0].to_owned(),
            presets,
        });
    }
    if item.info.ref_name == "Mercenary Warrant" {
        let id = "filters.preset_exact";
        return Ok(single(
            id,
            FilterPreset {
                id: id.to_owned(),
                filters: create_filters(item, &opts.filters(true)),
                stats: create_mercenary_filters(item)?,
            },
        ));
    }

    let unique = item.rarity == Some(ItemRarity::Unique);
    let category = item.category;
    if (item.info.craftable.is_none() && !unique)
        || item.is_unidentified
        || item.rarity == Some(ItemRarity::Normal)
        || (matches!(
            category,
            Some(C::Flask | C::Tincture | C::SanctumRelic | C::Idol)
        ) && !unique)
        || matches!(
            category,
            Some(
                C::Charm
                    | C::Map
                    | C::MemoryLine
                    | C::Invitation
                    | C::HeistContract
                    | C::HeistBlueprint
                    | C::Chart
                    | C::Sentinel
            )
        )
    {
        if !unique
            && ((category == Some(C::Map) && item.map_completion_reward.is_none())
                || category == Some(C::Chart))
        {
            let bulk = with_id(
                "filters.preset_bulk",
                exact(&item.stats_by_type, ExactMode::Bulk)?,
            );
            if item.rarity == Some(ItemRarity::Rare)
                && !item.is_unidentified
                && !item.info.area.as_ref().is_some_and(|a| a.blighted)
            {
                let props = with_id(
                    "filters.preset_pseudo",
                    exact(&item.stats_by_type, ExactMode::Props)?,
                );
                let special_chart = category == Some(C::Chart)
                    && item
                        .map_area
                        .as_ref()
                        .ok_or(Thrown("chart without area"))?
                        .area
                        .as_ref()
                        .ok_or(Thrown("chart area without info"))?
                        .special;
                return Ok(Presets {
                    active: if special_chart {
                        bulk.id.clone()
                    } else {
                        props.id.clone()
                    },
                    presets: vec![props, bulk],
                });
            }
            return Ok(single(&bulk.id.clone(), bulk));
        }

        let id = "filters.preset_exact";
        return Ok(single(
            id,
            with_id(id, exact(&item.stats_by_type, ExactMode::Default)?),
        ));
    }

    let pseudo = FilterPreset {
        id: "filters.preset_pseudo".to_owned(),
        filters: create_filters(item, &opts.filters(false)),
        stats: init_ui_mod_filters(item, range)?,
    };

    let likely_finished_item = unique
        || item
            .stats_by_type
            .iter()
            .any(|c| c.mod_type == ModifierType::Crafted)
        // quality > 20 can be used for selling bases, quality < 20 drops sometimes
        || (item.quality == Some(20.0) && !item.memory_strands.is_some_and(js::truthy))
        || item.is_corrupted.is_some()
        || item.is_mirrored;

    let has_crafting_value = item.is_synthesised
        || item.is_fractured
        || !item.influences.is_empty()
        || category == Some(C::ClusterJewel)
        || (category == Some(C::Jewel) && item.rarity == Some(ItemRarity::Magic))
        || (!matches!(category, Some(C::Jewel | C::AbyssJewel))
            && item.item_level.is_some_and(|l| l >= 82.0));

    if likely_finished_item || !has_crafting_value {
        return Ok(single(&pseudo.id.clone(), pseudo));
    }

    let base_item = with_id(
        "filters.preset_base_item",
        exact(&item.stats_by_type, ExactMode::Default)?,
    );
    Ok(Presets {
        active: pseudo.id.clone(),
        presets: vec![pseudo, base_item],
    })
}
