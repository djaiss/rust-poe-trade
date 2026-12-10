//! Stat filters, port of `renderer/src/web/price-check/filters/create-stat-filters.ts`.

use super::pseudo::{
    anointments, atzoatl, filter_pseudo, flasks, heist, item_property, maps, reflection, timeless,
};
use super::types::{
    FilterGroup, FilterOrGroup, FilterRoll, FilterTag, MinMax, OptionValue, StatFilter,
};
use super::util::{Dp, Rounding, percent_roll, percent_roll_delta, round_roll};
use poe_data::StatBetter;
use poe_parser::calc_q20::{QUALITY_CHANGING_ENCHANT, get_prop_quality};
use poe_parser::item::JEWELLERY;
use poe_parser::js;
use poe_parser::modifiers::{
    Generation, ModifierMechanic, ModifierType, StatCalculated, stat_sources_total,
    translate_stat_with_roll,
};
use poe_parser::stat_translations::RollGeneration;
use poe_parser::{ItemCategory as C, ItemRarity, ParsedItem, Thrown};

/// `FiltersCreationContext`.
pub struct Ctx<'a> {
    pub item: &'a ParsedItem,
    pub search_in_range: f64,
    pub filters: Vec<StatFilter>,
    pub groups: Vec<FilterGroup>,
    pub stats_by_type: Vec<StatCalculated>,
}

/// `opts.mode` of `createExactStatFilters`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExactMode {
    Default,
    Props,
    Bulk,
}

fn truthy(v: Option<f64>) -> bool {
    v.is_some_and(js::truthy)
}

/// `createExactStatFilters`.
///
/// # Errors
///
/// Where APT's code would throw.
#[allow(
    clippy::too_many_lines,
    reason = "straight port of APT's createExactStatFilters"
)]
pub fn create_exact_stat_filters(
    item: &ParsedItem,
    stats_by_type: &[StatCalculated],
    search_stat_range: f64,
    mode: ExactMode,
) -> Result<Vec<StatFilter>, Thrown> {
    if item.info.area.as_ref().is_some_and(|a| a.blighted) || item.category == Some(C::Invitation) {
        return Ok(Vec::new());
    }

    let mut keep_by_type = vec![
        ModifierType::Pseudo,
        ModifierType::Fractured,
        ModifierType::Enchant,
        ModifierType::Necropolis,
        ModifierType::Imbued,
    ];
    if item.influences.is_empty()
        && !item.is_fractured
        && !matches!(item.category, Some(C::Tincture | C::Idol | C::Chart))
    {
        keep_by_type.push(ModifierType::Implicit);
    }
    let magic_explicit = item.rarity == Some(ItemRarity::Magic)
        && !matches!(
            item.category,
            Some(
                C::ClusterJewel
                    | C::Map
                    | C::HeistContract
                    | C::HeistBlueprint
                    | C::Chart
                    | C::Sentinel
            )
        );
    let rare_idol = item.rarity == Some(ItemRarity::Rare) && item.category == Some(C::Idol);
    if magic_explicit || rare_idol {
        keep_by_type.push(ModifierType::Explicit);
    }
    if item.category == Some(C::Flask) {
        keep_by_type.push(ModifierType::Crafted);
    }

    let mut ctx = Ctx {
        item,
        search_in_range: if mode == ExactMode::Props {
            search_stat_range
        } else {
            js::min(2.0, search_stat_range)
        },
        filters: Vec::new(),
        groups: Vec::new(),
        stats_by_type: stats_by_type
            .iter()
            .filter(|calc| {
                keep_by_type.contains(&calc.mod_type)
                    || calc
                        .sources
                        .iter()
                        .any(|s| s.modifier.info.mechanic == Some(ModifierMechanic::RareOnly))
            })
            .cloned()
            .collect(),
    };

    item_property::filter_base_percentile(&mut ctx)?;
    item_property::filter_memory_strands(&mut ctx, None)?;
    item_property::filter_stored_experience(&mut ctx)?;
    maps::map_props(mode == ExactMode::Bulk, &mut ctx)?;
    maps::chart_props(mode == ExactMode::Bulk, &mut ctx)?;
    maps::valdo_bad_mods(&mut ctx)?;

    push_stat_filters(&mut ctx)?;

    if item.info.ref_name == "Chronicle of Atzoatl" {
        atzoatl::apply_rules(&mut ctx.filters)?;
        return Ok(ctx.filters);
    }
    if item.info.ref_name == "Mirrored Tablet" {
        reflection::apply_rules(&mut ctx.filters)?;
        return Ok(ctx.filters);
    }

    for filter in &mut ctx.filters {
        if filter.not {
            continue;
        }
        filter.hidden = None;
        if filter.tag == FilterTag::EXPLICIT {
            filter.disabled = !filter
                .sources
                .iter()
                .any(|s| s.modifier.info.tier.is_some_and(|t| t <= 2.0));
        } else if filter.tag != FilterTag::PROPERTY && filter.tag != FilterTag::PSEUDO {
            filter.disabled = false;
        }
        if filter.stat_ref == "# uses remaining" {
            let roll = filter
                .roll
                .as_mut()
                .ok_or(Thrown("uses remaining without roll"))?;
            roll.min = Some(roll.value);
            roll.default.min = roll.value;
            roll.default.max = roll.value;
        }
    }

    if item.category == Some(C::ClusterJewel) {
        apply_cluster_jewel_rules(&mut ctx.filters, true)?;
    }
    match item.category {
        Some(C::HeistContract | C::HeistBlueprint) => heist::apply_heist_rules(&mut ctx)?,
        Some(C::Flask) => {
            apply_flask_rules(&mut ctx.filters);
            flasks::apply_flask_hybrid_mod(&mut ctx)?;
        }
        Some(C::MemoryLine | C::SanctumRelic | C::Charm) => enable_all_filters(&mut ctx.filters),
        Some(C::Idol) => enable_good_rolled_filters(&mut ctx.filters, 0.66),
        _ => {}
    }

    Ok(ctx.filters)
}

fn push_stat_filters(ctx: &mut Ctx<'_>) -> Result<(), Thrown> {
    let new = ctx
        .stats_by_type
        .iter()
        .map(|calc| calculated_stat_to_filter(calc, ctx.search_in_range, ctx.item))
        .collect::<Result<Vec<_>, _>>()?;
    ctx.filters.extend(new);
    Ok(())
}

/// `initUiModFilters`.
///
/// # Errors
///
/// Where APT's code would throw.
pub fn init_ui_mod_filters(
    item: &ParsedItem,
    search_stat_range: f64,
) -> Result<Vec<FilterOrGroup>, Thrown> {
    let mut ctx = Ctx {
        item,
        filters: Vec::new(),
        groups: Vec::new(),
        search_in_range: if item.rarity == Some(ItemRarity::Normal) {
            100.0
        } else {
            search_stat_range
        },
        stats_by_type: item
            .stats_by_type
            .iter()
            .map(|calc| {
                let mut calc = calc.clone();
                if calc.mod_type == ModifierType::Fractured
                    && calc
                        .stat
                        .trade
                        .ids
                        .contains_key(ModifierType::Explicit.as_str())
                {
                    calc.mod_type = ModifierType::Explicit;
                }
                calc
            })
            .collect(),
    };

    item_property::filter_equipment_props(&mut ctx)?;
    if item.rarity == Some(ItemRarity::Unique) {
        item_property::filter_base_percentile(&mut ctx)?;
    }
    item_property::filter_memory_strands(&mut ctx, Some("hide_memory_strands"))?;
    if item.info.ref_name != "Split Personality" {
        filter_pseudo(&mut ctx)?;
    }
    if item
        .unique_base
        .as_ref()
        .is_some_and(|b| b.ref_name == "Timeless Jewel")
    {
        timeless::filter_timeless_jewel_keystones(&mut ctx)?;
    }

    if item.is_corrupted.is_none() && !item.is_mirrored {
        ctx.stats_by_type
            .retain(|m| m.mod_type != ModifierType::Fractured);
        ctx.stats_by_type.extend(
            item.stats_by_type
                .iter()
                .filter(|m| m.mod_type == ModifierType::Fractured)
                .cloned(),
        );
    }
    if item.is_veiled {
        ctx.stats_by_type
            .retain(|m| m.mod_type != ModifierType::Veiled);
    }

    push_stat_filters(&mut ctx)?;

    if item.is_veiled {
        for filter in &mut ctx.filters {
            filter.disabled = true;
        }
    }

    final_filter_tweaks(&mut ctx)?;

    Ok(ctx
        .filters
        .into_iter()
        .map(FilterOrGroup::Filter)
        .chain(ctx.groups.into_iter().map(FilterOrGroup::Group))
        .collect())
}

/// `calculatedStatToFilter`.
///
/// # Errors
///
/// Where APT's code would throw.
#[allow(
    clippy::too_many_lines,
    reason = "straight port of APT's calculatedStatToFilter"
)]
pub fn calculated_stat_to_filter(
    calc: &StatCalculated,
    mut percent: f64,
    item: &ParsedItem,
) -> Result<StatFilter, Thrown> {
    let StatCalculated {
        stat,
        sources,
        mod_type,
    } = calc;
    let mod_type = *mod_type;
    let trade_id = stat.trade.ids.get(mod_type.as_str()).cloned();

    let mut filter = if stat.trade.option {
        let first = sources
            .first()
            .ok_or(Thrown("option stat without source"))?;
        let mut f = StatFilter::new(
            trade_id,
            stat.stat_ref.clone(),
            first.stat.translation.string.clone(),
            if mod_type == ModifierType::Enchant {
                FilterTag::ENCHANT
            } else {
                FilterTag::VARIANT
            },
            false,
        );
        f.reminder_text.clone_from(&first.stat.stat.reminder_text);
        f.sources.clone_from(sources);
        f.option = Some(OptionValue {
            value: first
                .contributes
                .ok_or(Thrown("option source without contribution"))?
                .value,
        });
        Some(f)
    } else {
        None
    };

    let roll = stat_sources_total(sources, item.info.ref_name == "Mirrored Tablet");
    let translation = translate_stat_with_roll(calc, roll);

    let mut filter = if let Some(f) = filter.take() {
        f
    } else {
        let mut f = StatFilter::new(
            stat.trade.ids.get(mod_type.as_str()).cloned(),
            stat.stat_ref.clone(),
            translation.string.clone(),
            FilterTag::Type(mod_type),
            true,
        );
        f.oils = anointments::decode_oils(calc);
        f.reminder_text = sources
            .iter()
            .find_map(|s| s.stat.stat.reminder_text.clone());
        f.sources.clone_from(sources);
        f
    };

    if stat.better == StatBetter::NotComparable {
        if mod_type != ModifierType::Enchant {
            filter.tag = FilterTag::VARIANT;
        }
        if filter.oils.is_none() {
            filter.disabled = false;
        }
    }

    if matches!(mod_type, ModifierType::Implicit | ModifierType::Explicit) {
        if mod_type == ModifierType::Explicit
            && let Some(unique) = &item.info.unique
        {
            if let Some(fixed) = &unique.fixed_stats {
                if !fixed.contains(&filter.stat_ref) {
                    filter.tag = FilterTag::VARIANT;
                }
            } else if sources.iter().any(|s| {
                matches!(
                    s.modifier.info.generation,
                    Some(Generation::Prefix | Generation::Suffix)
                )
            }) {
                // recognized unveiled mods are overridden below, this is kept as fallback
                filter.tag = FilterTag::VARIANT;
            }
        }
        if let Some(mechanic) = sources.iter().find_map(|s| s.modifier.info.mechanic) {
            filter.tag = FilterTag::Mechanic(mechanic);
        }
    }

    if let Some(roll) = roll
        && filter.option.is_none()
    {
        let better = stat.better;
        if (item.rarity == Some(ItemRarity::Magic)
            && (item.is_unmodifiable || item.is_corrupted.is_some() || item.is_mirrored))
            || item.info.ref_name == "Viscera"
        {
            percent = 0.0;
        } else if item.rarity == Some(ItemRarity::Unique)
            || (item.rarity == Some(ItemRarity::Magic) && item.category == Some(C::Jewel))
            || sources.iter().any(|s| {
                s.modifier.info.tier == Some(1.0)
                    && s.modifier.info.mod_type == ModifierType::Fractured
            })
        {
            let perfect = (better == StatBetter::PositiveRoll && roll.value >= roll.max)
                || (better == StatBetter::NegativeRoll && roll.value <= roll.min);
            if perfect {
                percent = 0.0;
            }
        }

        let goodness = (better != StatBetter::NotComparable).then(|| {
            #[allow(clippy::float_cmp, reason = "APT compares the rolls exactly")]
            let flat = roll.min == roll.max;
            if flat {
                1.0
            } else {
                let g = (roll.value - roll.min) / (roll.max - roll.min);
                if better == StatBetter::NegativeRoll {
                    1.0 - g
                } else {
                    g
                }
            }
        });

        let dp = stat.dp
            || sources.iter().any(|s| {
                s.stat.stat.stat_ref == stat.stat_ref && s.stat.roll.is_some_and(|r| r.dp)
            });

        let bounds = MinMax {
            min: percent_roll(roll.min, -0.0, Rounding::Floor, Dp::Flag(dp)),
            max: percent_roll(roll.max, 0.0, Rounding::Ceil, Dp::Flag(dp)),
        };
        let mut default = if better == StatBetter::NotComparable {
            MinMax {
                min: roll.value,
                max: roll.value,
            }
        } else if item.rarity == Some(ItemRarity::Unique) {
            let delta = roll.max - roll.min;
            MinMax {
                min: percent_roll_delta(roll.value, delta, -percent, Rounding::Floor, dp),
                max: percent_roll_delta(roll.value, delta, percent, Rounding::Ceil, dp),
            }
        } else {
            MinMax {
                min: percent_roll(roll.value, -percent, Rounding::Floor, Dp::Flag(dp)),
                max: percent_roll(roll.value, percent, Rounding::Ceil, Dp::Flag(dp)),
            }
        };
        default.min = js::max(default.min, bounds.min);
        default.max = js::min(default.max, bounds.max);

        #[allow(clippy::float_cmp, reason = "APT compares the rolls exactly")]
        let variable = roll.min != roll.max;
        let mut filter_roll = FilterRoll {
            value: round_roll(roll.value, dp),
            min: None,
            max: None,
            default,
            bounds: (variable && better != StatBetter::NotComparable).then_some(bounds),
            trade_invert: stat.trade.inverted.then_some(true),
            dp,
            is_negated: false,
            goodness,
        };
        filter_fill_min_max(&mut filter_roll, better);
        if translation.negate {
            filter_adjustment_for_negate(&mut filter_roll);
        }
        filter.roll = Some(filter_roll);
    }

    Ok(filter)
}

fn hide_not_variable_stat(filter: &mut StatFilter, item: &ParsedItem) -> Result<(), Thrown> {
    if item.rarity != Some(ItemRarity::Unique)
        || (filter.tag != FilterTag::EXPLICIT && filter.tag != FilterTag::PROPERTY)
    {
        return Ok(());
    }

    // always show stat increased by Catalyst
    if truthy(item.quality)
        && item.category_in(JEWELLERY)
        && filter.sources.iter().any(|s| {
            truthy(s.modifier.info.roll_incr) && s.stat.roll.is_some_and(|r| !r.unscalable)
        })
    {
        return Ok(());
    }

    // always show scalable stat on corrupted item
    let has_roll_and_scalable = filter
        .sources
        .iter()
        .any(|s| s.stat.roll.is_some_and(|r| !r.unscalable));
    if item.is_corrupted.is_some() && has_roll_and_scalable {
        let is_vvo_corrupted = item.new_mods.iter().any(|m| {
            m.stats.iter().any(|s| {
                s.roll
                    .is_some_and(|r| r.generation == Some(RollGeneration::Volatile))
            })
        });
        if !is_vvo_corrupted {
            // some stat not being reduced compared to other VVO corrupted items can be important
            filter.disabled = false;
        }
        return Ok(());
    }

    let has_bounds = filter.roll.as_ref().map(|r| r.bounds.is_some());
    match has_bounds {
        None => {
            filter.hidden = Some("filters.hide_const_roll".to_owned());
            filter.disabled = true;
        }
        Some(false) => {
            clear_roll_min_max(filter);
            filter.hidden = Some("filters.hide_const_roll".to_owned());
            filter.disabled = true;
        }
        Some(true) => {
            #[allow(clippy::float_cmp, reason = "APT compares the rolls exactly")]
            let constant = filter
                .sources
                .iter()
                .all(|s| s.stat.roll.is_none_or(|r| r.min == r.max));
            let affected = filter
                .first_trade_id()?
                .is_some_and(|id| item_property::BASE_PCTL_AFFECTED_IDS.contains(&id));
            if affected && constant && get_prop_quality(item) < 21.0 {
                clear_roll_min_max(filter);
                filter.hidden = Some("hide_variable_by_base_percentile_only".to_owned());
                filter.disabled = true;
            }
        }
    }

    if item.is_foulborn && filter.tag == FilterTag::EXPLICIT {
        // some mod not being replaced with foulborn one can be important
        filter.disabled = false;
    }
    Ok(())
}

fn clear_roll_min_max(filter: &mut StatFilter) {
    if let Some(roll) = &mut filter.roll {
        roll.min = None;
        roll.max = None;
    }
}

fn filter_fill_min_max(roll: &mut FilterRoll, better: StatBetter) {
    match better {
        StatBetter::PositiveRoll => roll.min = Some(roll.default.min),
        StatBetter::NegativeRoll => roll.max = Some(roll.default.max),
        StatBetter::NotComparable => {
            roll.min = Some(roll.default.min);
            roll.max = Some(roll.default.max);
        }
    }
}

fn filter_adjustment_for_negate(roll: &mut FilterRoll) {
    roll.trade_invert = Some(!roll.trade_invert.unwrap_or(false));
    roll.is_negated = true;
    let swap = roll.clone();
    if let (Some(b), Some(sb)) = (&mut roll.bounds, swap.bounds) {
        b.min = -sb.max;
        b.max = -sb.min;
    }
    roll.default.min = -swap.default.max;
    roll.default.max = -swap.default.min;
    roll.value = -swap.value;
    roll.min = swap.max.map(|v| -v);
    roll.max = swap.min.map(|v| -v);
}

fn final_filter_tweaks(ctx: &mut Ctx<'_>) -> Result<(), Thrown> {
    let item = ctx.item;

    if item.category == Some(C::ClusterJewel) && item.rarity != Some(ItemRarity::Unique) {
        apply_cluster_jewel_rules(&mut ctx.filters, false)?;
    } else if item.category == Some(C::Flask) {
        apply_flask_rules(&mut ctx.filters);
        flasks::apply_flask_hybrid_mod(ctx)?;
    }

    if let Some(empty) = show_has_empty_modifier(item) {
        let mut filter = StatFilter::new(
            Some(vec!["item.has_empty_modifier".to_owned()]),
            "1 Empty or Crafted Modifier",
            "1 Empty or Crafted Modifier",
            FilterTag::PSEUDO,
            true,
        );
        filter.hidden = Some("filters.hide_empty_mod".to_owned());
        filter.option = Some(OptionValue { value: empty });
        ctx.filters.push(filter);
    }

    if matches!(item.category, Some(C::Amulet | C::Ring)) {
        anointments::apply_anointment_rules(&mut ctx.filters, item);
    }

    for filter in &mut ctx.filters {
        hide_not_variable_stat(filter, item)?;

        if filter.tag == FilterTag::ENCHANT {
            if QUALITY_CHANGING_ENCHANT.contains(&filter.stat_ref.as_str()) {
                filter.hidden = Some("hide_enchant_meta_stat".to_owned());
            }
        } else if filter.tag == FilterTag::FRACTURED {
            let m = item
                .stats_by_type
                .iter()
                .find(|m| m.stat.stat_ref == filter.stat_ref)
                .ok_or(Thrown("fractured filter without stat"))?;
            if m.stat
                .trade
                .ids
                .contains_key(ModifierType::Explicit.as_str())
            {
                // hide only if fractured mod has corresponding explicit variant
                filter.hidden = Some("filters.hide_for_crafting".to_owned());
            }
        } else if filter
            .sources
            .first()
            .is_some_and(|s| s.stat.stat.jewellery_quality.is_some())
        {
            filter.hidden = Some("hide_jewellery_quality".to_owned());
        } else if filter.tag == FilterTag::IMPLICIT {
            if item.rarity == Some(ItemRarity::Unique)
                && item.is_corrupted.is_none()
                && item.category != Some(C::Jewel)
            {
                // hide not Corrupted, Vestigial implicits etc., that were not consumed by pseudo stats
                filter.hidden = Some("hide_unique_base_implicit".to_owned());
                filter.disabled = true;
            }
        } else if matches!(
            filter.tag,
            FilterTag::Mechanic(ModifierMechanic::Foulborn | ModifierMechanic::Vestigial)
        ) || filter.tag == FilterTag::VARIANT
        {
            filter.disabled = false;
        }
    }

    let mut base_percentile = None;
    for (i, filter) in ctx.filters.iter().enumerate() {
        if filter.first_trade_id()? == Some("item.base_percentile") {
            base_percentile = Some(i);
            break;
        }
    }
    if let Some(i) = base_percentile
        && item.rarity == Some(ItemRarity::Unique)
    {
        let mut has_visible_armour_prop = false;
        for filter in &ctx.filters {
            let affected = filter
                .first_trade_id()?
                .is_some_and(|id| item_property::BASE_PCTL_AFFECTED_IDS.contains(&id));
            if affected && filter.hidden.is_none() {
                has_visible_armour_prop = true;
                break;
            }
        }
        if has_visible_armour_prop {
            ctx.filters[i].hidden = Some("hide_redundant".to_owned());
            ctx.filters[i].disabled = true;
        }
    }

    if item.rarity == Some(ItemRarity::Unique) {
        let count_visible = ctx.filters.iter().filter(|f| f.hidden.is_none()).count();
        if count_visible <= 3 {
            enable_all_filters(&mut ctx.filters);
        }
    }
    Ok(())
}

fn apply_cluster_jewel_rules(filters: &mut [StatFilter], exact: bool) -> Result<(), Thrown> {
    for filter in filters {
        if filter.stat_ref == "# Added Passive Skills are Jewel Sockets" {
            filter.hidden = Some("filters.hide_const_roll".to_owned());
            filter.disabled = true;
        }

        // https://www.poewiki.net/wiki/Cluster_Jewel#Optimal_passive_skill_amounts
        if filter.stat_ref == "Adds # Passive Skills" {
            filter.disabled = false;
            let roll = filter
                .roll
                .as_mut()
                .ok_or(Thrown("passive skills without roll"))?;
            let v = roll.value;
            #[allow(clippy::float_cmp, reason = "passive skill counts are small integers")]
            if v == 4.0 {
                // 4 is [_, 5]
                roll.max = Some(5.0);
            } else if v == 5.0 && exact {
                // 5 is [5, 5] (and [_, 5] for Rare jewel)
                roll.min = Some(roll.default.min);
            } else if [3.0, 6.0, 10.0, 11.0, 12.0].contains(&v) {
                // 3, 6, 10, 11, 12 are [n, _]
                roll.min = Some(roll.default.min);
                roll.max = None;
            }
            // else 2, 5(Rare), 8, 9 are [_ , n]
        }
    }
    Ok(())
}

fn apply_flask_rules(filters: &mut [StatFilter]) {
    let used_enkindling = filters
        .iter()
        .any(|f| f.stat_ref == "Gains no Charges during Flask Effect");
    for filter in filters {
        if filter.tag == FilterTag::ENCHANT && !used_enkindling {
            filter.hidden = Some("hide_harvest_and_instilling".to_owned());
            filter.disabled = true;
        }
    }
}

/// `showHasEmptyModifier`: `ItemHasEmptyModifier` (1 prefix, 2 suffix) or `false`.
fn show_has_empty_modifier(item: &ParsedItem) -> Option<f64> {
    if item.rarity != Some(ItemRarity::Rare) || item.is_corrupted.is_some() || item.is_mirrored {
        return None;
    }
    let random_mods: Vec<_> = item
        .new_mods
        .iter()
        .filter(|m| {
            matches!(
                m.info.mod_type,
                ModifierType::Explicit
                    | ModifierType::Fractured
                    | ModifierType::Veiled
                    | ModifierType::Crafted
            )
        })
        .collect();
    let crafted = random_mods
        .iter()
        .find(|m| m.info.mod_type == ModifierType::Crafted);

    if (random_mods.len() == 5 && crafted.is_none())
        || (random_mods.len() == 6 && crafted.is_some())
    {
        let count = |g: Generation| {
            random_mods
                .iter()
                .filter(|m| m.info.generation == Some(g))
                .count()
        };
        let mut prefixes = count(Generation::Prefix);
        let mut suffixes = count(Generation::Suffix);
        if let Some(c) = crafted {
            if c.info.generation == Some(Generation::Prefix) {
                prefixes = prefixes.wrapping_sub(1);
            } else {
                suffixes = suffixes.wrapping_sub(1);
            }
        }
        if prefixes == 2 {
            return Some(1.0);
        }
        if suffixes == 2 {
            return Some(2.0);
        }
    }
    None
}

pub(crate) fn enable_all_filters(filters: &mut [StatFilter]) {
    for filter in filters {
        if filter.hidden.is_none() {
            filter.disabled = false;
        }
    }
}

fn enable_good_rolled_filters(filters: &mut [StatFilter], above_pct: f64) {
    for filter in filters {
        if filter.hidden.is_some() {
            continue;
        }
        match filter.roll.as_ref().and_then(|r| r.goodness) {
            None => filter.disabled = false,
            Some(g) if g >= above_pct => filter.disabled = false,
            Some(_) => {}
        }
    }
}
