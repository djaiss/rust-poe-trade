//! Port of `filters/pseudo/item-property.ts`.

use crate::filters::stat_filters::{Ctx, calculated_stat_to_filter};
use crate::filters::types::{FilterTag, StatFilter};
use poe_data::{Stat, StatBetter, StatMatcher, StatTrade};
use poe_parser::calc_q20::{self, PropStats, calc_prop_bounds, prop_at_20_quality};
use poe_parser::item::{ARMOUR, WEAPON};
use poe_parser::js;
use poe_parser::modifiers::{
    ModifierInfo, ModifierType, ParsedModifier, StatCalculated, StatRoll, StatSource,
};
use poe_parser::stat_translations::{ParsedStat, Roll};
use poe_parser::{ItemCategory as C, ParsedItem, Thrown};
use std::collections::BTreeMap;

pub const BASE_PCTL_AFFECTED_IDS: &[&str] = &[
    "item.armour",
    "item.evasion_rating",
    "item.energy_shield",
    "item.ward",
];

/// `Number.MAX_SAFE_INTEGER`.
pub const MAX_SAFE_INTEGER: f64 = 9_007_199_254_740_991.0;

fn bounded(value: f64, min: f64, max: f64) -> StatRoll {
    StatRoll { value, min, max }
}

/// `filterEquipmentProps`.
///
/// # Errors
///
/// Where APT's code would throw.
pub fn filter_equipment_props(ctx: &mut Ctx<'_>) -> Result<(), Thrown> {
    if ctx.item.category_in(ARMOUR) {
        armour_props(ctx)?;
    }
    if ctx.item.category_in(WEAPON) {
        weapon_props(ctx)?;
    }
    Ok(())
}

/// `filterBasePercentile`.
///
/// # Errors
///
/// Where APT's code would throw.
pub fn filter_base_percentile(ctx: &mut Ctx<'_>) -> Result<(), Thrown> {
    if let Some(pct) = ctx.item.base_percentile {
        let filter = prop_to_filter(
            Prop {
                disabled: Some(pct < 50.0),
                ..Prop::new(
                    "Base Percentile: #%",
                    "item.base_percentile",
                    Some(bounded(pct, 0.0, 100.0)),
                )
            },
            ctx.item,
            ctx.search_in_range,
        )?;
        ctx.filters.push(filter);
    }
    Ok(())
}

/// `filterMemoryStrands`.
///
/// # Errors
///
/// Where APT's code would throw.
pub fn filter_memory_strands(ctx: &mut Ctx<'_>, hidden: Option<&str>) -> Result<(), Thrown> {
    if let Some(strands) = ctx.item.memory_strands {
        let filter = prop_to_filter(
            Prop {
                disabled: Some(strands < 60.0 || hidden.is_some()),
                hidden: hidden.map(str::to_owned),
                ..Prop::new(
                    "Memory Strands: #",
                    "item.memory_strands",
                    Some(bounded(strands, 0.0, 100.0)),
                )
            },
            ctx.item,
            ctx.search_in_range,
        )?;
        ctx.filters.push(filter);
    }
    Ok(())
}

/// `filterStoredExperience`.
///
/// # Errors
///
/// Where APT's code would throw.
pub fn filter_stored_experience(ctx: &mut Ctx<'_>) -> Result<(), Thrown> {
    if let Some(xp) = ctx.item.stored_experience {
        let filter = prop_to_filter(
            Prop {
                disabled: Some(false),
                ..Prop::new(
                    "Stored Experience: # (millions)",
                    "item.stored_experience",
                    Some(bounded(xp / 1_000_000.0, 0.0, MAX_SAFE_INTEGER)),
                )
            },
            ctx.item,
            ctx.search_in_range,
        )?;
        ctx.filters.push(filter);
    }
    Ok(())
}

const BLOCK_STATS: PropStats = PropStats {
    flat: &["+#% Chance to Block"],
    incr: &["#% increased Chance to Block"],
};

fn armour_stats() -> Vec<&'static str> {
    let q = [
        calc_q20::ARMOUR,
        calc_q20::EVASION,
        calc_q20::ENERGY_SHIELD,
        calc_q20::WARD,
    ];
    let mut out: Vec<&str> = q.iter().flat_map(|p| p.flat.iter().copied()).collect();
    out.extend(q.iter().flat_map(|p| p.incr.iter().copied()));
    out.extend(BLOCK_STATS.flat);
    out.extend(BLOCK_STATS.incr);
    out
}

fn truthy(v: Option<f64>) -> Option<f64> {
    v.filter(|v| js::truthy(*v))
}

fn armour_props(ctx: &mut Ctx<'_>) -> Result<(), Thrown> {
    let item = ctx.item;
    let base_info = item.unique_base.as_ref().unwrap_or(&item.info);
    let armour = base_info.armour.as_ref();
    let single = is_single_attr_armour(item);

    let defences = [
        (
            item.armour_ar,
            calc_q20::ARMOUR,
            armour.and_then(|a| a.ar),
            "Armour: #",
            "item.armour",
        ),
        (
            item.armour_ev,
            calc_q20::EVASION,
            armour.and_then(|a| a.ev),
            "Evasion Rating: #",
            "item.evasion_rating",
        ),
        (
            item.armour_es,
            calc_q20::ENERGY_SHIELD,
            armour.and_then(|a| a.es),
            "Energy Shield: #",
            "item.energy_shield",
        ),
        (
            item.armour_ward,
            calc_q20::WARD,
            armour.and_then(|a| a.ward),
            "Ward: #",
            "item.ward",
        ),
    ];
    for (value, stats, bounds, stat_ref, trade_id) in defences {
        if let Some(value) = truthy(value) {
            let q20 = prop_at_20_quality(value, stats, bounds, item)?;
            let filter = prop_to_filter(
                Prop {
                    sources: q20.sources,
                    disabled: Some(!single),
                    ..Prop::new(stat_ref, trade_id, Some(q20.roll))
                },
                item,
                ctx.search_in_range,
            )?;
            ctx.filters.push(filter);
        }
    }

    if let Some(block) = truthy(item.armour_block) {
        let block = calc_prop_bounds(block, BLOCK_STATS, item)?;
        let filter = prop_to_filter(
            Prop {
                sources: block.sources,
                disabled: Some(true),
                ..Prop::new("Block: #%", "item.block", Some(block.roll))
            },
            item,
            ctx.search_in_range,
        )?;
        ctx.filters.push(filter);
    }

    if [
        item.armour_ar,
        item.armour_ev,
        item.armour_es,
        item.armour_ward,
        item.armour_block,
    ]
    .into_iter()
    .any(|v| truthy(v).is_some())
    {
        remove_used_stats(ctx, &armour_stats());
    }
    Ok(())
}

/// `WEAPON_STATS`.
#[must_use]
pub fn weapon_stats() -> Vec<&'static str> {
    let mut out: Vec<&str> = calc_q20::PHYSICAL_DAMAGE.flat.to_vec();
    out.extend(calc_q20::PHYSICAL_DAMAGE.incr);
    out.extend([
        "#% increased Attack Speed",
        "#% increased Critical Strike Chance",
        // "Adds # to # Chaos Damage",
        "Adds # to # Lightning Damage",
        "Adds # to # Cold Damage",
        "Adds # to # Fire Damage",
    ]);
    out
}

fn mul(a: StatRoll, b: StatRoll) -> StatRoll {
    StatRoll {
        value: a.value * b.value,
        min: a.min * b.min,
        max: a.max * b.max,
    }
}

#[allow(clippy::too_many_lines, reason = "straight port of APT's weaponProps")]
fn weapon_props(ctx: &mut Ctx<'_>) -> Result<(), Thrown> {
    let item = ctx.item;
    let range = ctx.search_in_range;

    let attack_speed = calc_prop_bounds(
        item.weapon_as.unwrap_or(0.0),
        PropStats {
            incr: &["#% increased Attack Speed"],
            flat: &[],
        },
        item,
    )?;
    let phys_q20 = prop_at_20_quality(
        item.weapon_physical.unwrap_or(0.0),
        calc_q20::PHYSICAL_DAMAGE,
        None,
        item,
    )?;
    let pdps_q20 = mul(phys_q20.roll, attack_speed.roll);

    let ele_dmg = calc_prop_bounds(
        item.weapon_elemental.unwrap_or(0.0),
        PropStats {
            flat: &[
                "Adds # to # Lightning Damage",
                "Adds # to # Cold Damage",
                "Adds # to # Fire Damage",
            ],
            incr: &[],
        },
        item,
    )?;
    let edps = mul(ele_dmg.roll, attack_speed.roll);
    let dps = StatRoll {
        value: pdps_q20.value + edps.value,
        min: pdps_q20.min + edps.min,
        max: pdps_q20.max + edps.max,
    };

    if truthy(item.weapon_elemental).is_some() {
        if truthy(item.weapon_physical).is_some() {
            let filter = prop_to_filter(
                Prop {
                    disabled: Some(false),
                    ..Prop::new("Total DPS: #", "item.total_dps", Some(dps))
                },
                item,
                range,
            )?;
            ctx.filters.push(filter);
        }
        let low = edps.value / dps.value < 0.67;
        let filter = prop_to_filter(
            Prop {
                disabled: Some(low),
                hidden: low.then(|| "filters.hide_ele_dps".to_owned()),
                ..Prop::new("Elemental DPS: #", "item.elemental_dps", Some(edps))
            },
            item,
            range,
        )?;
        ctx.filters.push(filter);
    }

    if truthy(item.weapon_physical).is_some() {
        let low = pdps_q20.value / dps.value < 0.67;
        let filter = prop_to_filter(
            Prop {
                disabled: Some(!is_pdps_important(item) || low),
                hidden: low.then(|| "filters.hide_phys_dps".to_owned()),
                ..Prop::new("Physical DPS: #", "item.physical_dps", Some(pdps_q20))
            },
            item,
            range,
        )?;
        ctx.filters.push(filter);
    }

    let filter = prop_to_filter(
        Prop {
            sources: attack_speed.sources,
            dp: Some(true),
            disabled: Some(true),
            ..Prop::new("Attacks per Second: #", "item.aps", Some(attack_speed.roll))
        },
        item,
        range,
    )?;
    ctx.filters.push(filter);

    if let Some(crit) = truthy(item.weapon_crit) {
        let crit = calc_prop_bounds(
            crit,
            PropStats {
                incr: &["#% increased Critical Strike Chance"],
                flat: &[],
            },
            item,
        )?;
        let filter = prop_to_filter(
            Prop {
                sources: crit.sources,
                dp: Some(true),
                disabled: Some(true),
                ..Prop::new("Critical Strike Chance: #%", "item.crit", Some(crit.roll))
            },
            item,
            range,
        )?;
        ctx.filters.push(filter);
    }

    if [
        item.weapon_as,
        item.weapon_crit,
        item.weapon_elemental,
        item.weapon_physical,
    ]
    .into_iter()
    .any(|v| truthy(v).is_some())
    {
        remove_used_stats(ctx, &weapon_stats());
    }
    Ok(())
}

fn remove_used_stats(ctx: &mut Ctx<'_>, stats: &[&str]) {
    ctx.stats_by_type
        .retain(|m| !stats.contains(&m.stat.stat_ref.as_str()));
}

fn is_single_attr_armour(item: &ParsedItem) -> bool {
    [
        item.armour_ar,
        item.armour_ev,
        item.armour_es,
        item.armour_ward,
    ]
    .into_iter()
    .flatten()
    .count()
        == 1
}

fn is_pdps_important(item: &ParsedItem) -> bool {
    matches!(
        item.category,
        Some(
            C::OneHandedAxe
                | C::TwoHandedAxe
                | C::OneHandedSword
                | C::TwoHandedSword
                | C::Bow
                | C::Warstaff
        )
    )
}

/// Options of `propToFilter`.
pub struct Prop {
    pub stat_ref: String,
    pub trade_id: &'static str,
    pub roll: Option<StatRoll>,
    pub sources: Vec<StatSource>,
    pub dp: Option<bool>,
    pub disabled: Option<bool>,
    pub hidden: Option<String>,
}

impl Prop {
    #[must_use]
    pub fn new(
        stat_ref: impl Into<String>,
        trade_id: &'static str,
        roll: Option<StatRoll>,
    ) -> Self {
        Self {
            stat_ref: stat_ref.into(),
            trade_id,
            roll,
            sources: Vec::new(),
            dp: None,
            disabled: None,
            hidden: None,
        }
    }
}

/// A stat built on the fly for an internal trade id.
#[must_use]
pub fn synthetic_stat(stat_ref: &str, trade_id: &str) -> Stat {
    Stat {
        stat_ref: stat_ref.to_owned(),
        dp: false,
        matchers: vec![StatMatcher {
            string: stat_ref.to_owned(),
            advanced: None,
            negate: false,
            value: None,
        }],
        better: StatBetter::PositiveRoll,
        mod_family: None,
        reminder_text: None,
        from_area_mods: None,
        anointments: None,
        mercenary: None,
        jewellery_quality: None,
        trade: StatTrade {
            inverted: false,
            option: false,
            ids: BTreeMap::from([("pseudo".to_owned(), vec![trade_id.to_owned()])]),
        },
    }
}

/// `propToFilter`.
///
/// # Errors
///
/// Where APT's code would throw.
pub fn prop_to_filter(
    opts: Prop,
    item: &ParsedItem,
    search_in_range: f64,
) -> Result<StatFilter, Thrown> {
    let stat = synthetic_stat(&opts.stat_ref, opts.trade_id);
    let sources = opts.sources;
    let mut filter = no_source_pseudo_to_filter(
        NoSourcePseudo {
            pseudo: stat,
            roll: opts.roll,
            dp: opts.dp,
            disabled: opts.disabled,
            hidden: opts.hidden,
        },
        item,
        search_in_range,
    )?;
    filter.tag = FilterTag::PROPERTY;
    filter.sources = sources;
    Ok(filter)
}

/// Options of `noSourcePseudoToFilter`.
pub struct NoSourcePseudo {
    pub pseudo: Stat,
    pub roll: Option<StatRoll>,
    pub dp: Option<bool>,
    pub disabled: Option<bool>,
    pub hidden: Option<String>,
}

/// `noSourcePseudoToFilter`.
///
/// # Errors
///
/// Where APT's code would throw.
pub fn no_source_pseudo_to_filter(
    opts: NoSourcePseudo,
    item: &ParsedItem,
    search_in_range: f64,
) -> Result<StatFilter, Thrown> {
    let translation = opts
        .pseudo
        .matchers
        .first()
        .cloned()
        .ok_or(Thrown("stat without matcher"))?;
    let source = StatSource {
        modifier: ParsedModifier {
            info: ModifierInfo::of_type(ModifierType::Pseudo),
            stats: Vec::new(),
        },
        stat: ParsedStat {
            stat: opts.pseudo.clone(),
            translation,
            roll: opts.roll.map(|r| Roll {
                dp: opts.dp.unwrap_or(false),
                unscalable: false,
                generation: None,
                value: r.value,
                min: r.min,
                max: r.max,
            }),
        },
        contributes: opts.roll,
    };
    let calc = StatCalculated {
        stat: opts.pseudo,
        mod_type: ModifierType::Pseudo,
        sources: vec![source],
    };
    let mut filter = calculated_stat_to_filter(&calc, search_in_range, item)?;
    filter.sources = Vec::new();
    if let Some(disabled) = opts.disabled {
        filter.disabled = disabled;
    }
    if opts.hidden.is_some() {
        filter.hidden = opts.hidden;
    }
    Ok(filter)
}
