//! Properties at 20% quality, port of `renderer/src/parser/calc-q20.ts`.

use crate::Thrown;
use crate::item::ParsedItem;
use crate::js;
use crate::modifiers::{StatRoll, StatSource, stat_sources_total};

/// Stat references contributing to a property, flat and increased.
#[derive(Debug, Clone, Copy)]
pub struct PropStats {
    pub flat: &'static [&'static str],
    pub incr: &'static [&'static str],
}

pub const ARMOUR: PropStats = PropStats {
    flat: &["+# to Armour"],
    incr: &[
        "#% increased Armour",
        "#% increased Armour and Energy Shield",
        "#% increased Armour and Evasion",
        "#% increased Armour, Evasion and Energy Shield",
    ],
};
pub const EVASION: PropStats = PropStats {
    flat: &["+# to Evasion Rating"],
    incr: &[
        "#% increased Evasion Rating",
        "#% increased Armour and Evasion",
        "#% increased Evasion and Energy Shield",
        "#% increased Armour, Evasion and Energy Shield",
    ],
};
pub const ENERGY_SHIELD: PropStats = PropStats {
    flat: &["+# to maximum Energy Shield"],
    incr: &[
        "#% increased Energy Shield",
        "#% increased Armour and Energy Shield",
        "#% increased Evasion and Energy Shield",
        "#% increased Armour, Evasion and Energy Shield",
    ],
};
pub const WARD: PropStats = PropStats {
    flat: &["+# to Ward"],
    incr: &["#% increased Ward"],
};
pub const PHYSICAL_DAMAGE: PropStats = PropStats {
    flat: &["Adds # to # Physical Damage"],
    incr: &["#% increased Physical Damage"],
};

/// `QUALITY_CHANGING_ENCHANT`.
pub const QUALITY_CHANGING_ENCHANT: &[&str] = &[
    "Quality does not increase Defences",
    "Quality does not increase Physical Damage",
];

fn has_quality_changing_enchant(item: &ParsedItem) -> bool {
    item.stats_by_type
        .iter()
        .any(|calc| QUALITY_CHANGING_ENCHANT.contains(&calc.stat.stat_ref.as_str()))
}

/// `getTradeMaxQuality`.
#[must_use]
pub fn get_trade_max_quality(item: &ParsedItem) -> f64 {
    if has_quality_changing_enchant(item) {
        return 0.0;
    }
    // currently Trade Site applies 20% to everything else, including Mirrored items
    js::max(20.0, item.quality.unwrap_or(0.0))
}

/// `getPropQuality`.
#[must_use]
pub fn get_prop_quality(item: &ParsedItem) -> f64 {
    if has_quality_changing_enchant(item) {
        return 0.0;
    }
    item.quality.unwrap_or(0.0)
}

/// A property roll and the modifiers it comes from.
#[derive(Debug, Clone, PartialEq)]
pub struct PropRoll {
    pub roll: StatRoll,
    pub sources: Vec<StatSource>,
}

/// `propAt20Quality`.
pub fn prop_at_20_quality(
    total: f64,
    stats: PropStats,
    bounds: Option<[f64; 2]>,
    item: &ParsedItem,
) -> Result<PropRoll, Thrown> {
    let (incr, flat, sources) = calc_prop_base(stats, item)?;
    let base = calc_flat(total, incr.value, get_prop_quality(item)) - flat.value;
    let [base_min, base_max] = bounds.unwrap_or([base, base]);
    let quality = get_trade_max_quality(item);
    let roll = if base.is_nan() {
        StatRoll {
            value: 0.0,
            min: 0.0,
            max: 0.0,
        }
    } else {
        StatRoll {
            value: calc_increased(base + flat.value, incr.value, quality),
            min: calc_increased(base_min + flat.min, incr.min, quality),
            max: calc_increased(base_max + flat.max, incr.max, quality),
        }
    };
    Ok(PropRoll {
        roll,
        sources: without_contributions(sources),
    })
}

fn without_contributions(sources: Vec<StatSource>) -> Vec<StatSource> {
    sources
        .into_iter()
        .map(|s| StatSource {
            contributes: None,
            ..s
        })
        .collect()
}

/// `calcPropBounds`.
pub fn calc_prop_bounds(
    total: f64,
    stats: PropStats,
    item: &ParsedItem,
) -> Result<PropRoll, Thrown> {
    let (incr, flat, sources) = calc_prop_base(stats, item)?;
    let base = calc_flat(total, incr.value, 0.0) - flat.value;
    let roll = StatRoll {
        value: calc_increased(base + flat.value, incr.value, 0.0),
        min: calc_increased(base + flat.min, incr.min, 0.0),
        max: calc_increased(base + flat.max, incr.max, 0.0),
    };
    let sources = if !stats.incr.is_empty() && !stats.flat.is_empty() {
        without_contributions(sources)
    } else if !stats.incr.is_empty() {
        sources
            .into_iter()
            .map(|s| {
                let c = s.contributes.ok_or(Thrown("source without contribution"))?;
                Ok(StatSource {
                    contributes: Some(StatRoll {
                        value: base * c.value / 100.0,
                        min: base * c.min / 100.0,
                        max: base * c.max / 100.0,
                    }),
                    ..s
                })
            })
            .collect::<Result<_, Thrown>>()?
    } else {
        sources
    };
    Ok(PropRoll { roll, sources })
}

/// `calcPropPercentile`.
pub fn calc_prop_percentile(
    total: f64,
    [min, max]: [f64; 2],
    stats: PropStats,
    item: &ParsedItem,
) -> Result<f64, Thrown> {
    let (incr, flat, _) = calc_prop_base(stats, item)?;
    let roll = calc_flat(total, incr.value, get_prop_quality(item)) - flat.value;
    let result = js::round(((roll - min) / (max - min)) * 100.0);
    Ok(js::min(js::max(result, 0.0), 100.0))
}

fn calc_prop_base(
    stats: PropStats,
    item: &ParsedItem,
) -> Result<(StatRoll, StatRoll, Vec<StatSource>), Thrown> {
    let zero = StatRoll {
        value: 0.0,
        min: 0.0,
        max: 0.0,
    };
    let (mut incr, mut flat) = (zero, zero);
    let mut sources = Vec::new();
    for calc in &item.stats_by_type {
        let r = calc.stat.stat_ref.as_str();
        let total = if stats.flat.contains(&r) {
            &mut flat
        } else if stats.incr.contains(&r) {
            &mut incr
        } else {
            continue;
        };
        let roll =
            stat_sources_total(&calc.sources, false).ok_or(Thrown("property stat without roll"))?;
        total.value += roll.value;
        total.min += roll.min;
        total.max += roll.max;
        sources.extend(calc.sources.iter().cloned());
    }
    Ok((incr, flat, sources))
}

fn calc_flat(total: f64, incr_pct: f64, more_pct: f64) -> f64 {
    // NaN when `morePct` or `incrPct` is -100: the original roll cannot be known
    total / (1.0 + more_pct / 100.0) / (1.0 + incr_pct / 100.0)
}

fn calc_increased(flat: f64, incr_pct: f64, more_pct: f64) -> f64 {
    flat * (1.0 + incr_pct / 100.0) * (1.0 + more_pct / 100.0)
}
