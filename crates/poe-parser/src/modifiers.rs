//! Modifiers, port of `renderer/src/parser/modifiers.ts` and `advanced-mod-desc.ts`.

use crate::Thrown;
use crate::js;
use crate::ser;
use crate::stat_translations::ParsedStat;
use poe_data::{CLIENT_STRINGS as S, Stat};
use serde::Serialize;

pub const SCOURGE_LINE: &str = " (scourge)";
pub const ENCHANT_LINE: &str = " (enchant)";
pub const IMPLICIT_LINE: &str = " (implicit)";

/// `ModifierType`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ModifierType {
    Pseudo,
    Explicit,
    Implicit,
    Crafted,
    Enchant,
    Scourge,
    Necropolis,
    Veiled,
    Fractured,
    Imbued,
}

impl ModifierType {
    /// The type as written in trade stat ids (`explicit`).
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pseudo => "pseudo",
            Self::Explicit => "explicit",
            Self::Implicit => "implicit",
            Self::Crafted => "crafted",
            Self::Enchant => "enchant",
            Self::Scourge => "scourge",
            Self::Necropolis => "necropolis",
            Self::Veiled => "veiled",
            Self::Fractured => "fractured",
            Self::Imbued => "imbued",
        }
    }
}

/// `ModifierMechanic`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum ModifierMechanic {
    #[serde(rename = "synthesised")]
    Synthesised,
    #[serde(rename = "corrupted")]
    Corruption,
    #[serde(rename = "eldritch")]
    Eldritch,
    #[serde(rename = "foulborn")]
    Foulborn,
    #[serde(rename = "vestigial")]
    Vestigial,
    #[serde(rename = "explicit-rareonly")]
    RareOnly,
    #[serde(rename = "explicit-shaper")]
    Shaper,
    #[serde(rename = "explicit-elder")]
    Elder,
    #[serde(rename = "explicit-crusader")]
    Crusader,
    #[serde(rename = "explicit-hunter")]
    Hunter,
    #[serde(rename = "explicit-redeemer")]
    Redeemer,
    #[serde(rename = "explicit-warlord")]
    Warlord,
    #[serde(rename = "explicit-delve")]
    Delve,
    #[serde(rename = "explicit-veiled")]
    Unveiled,
    #[serde(rename = "explicit-incursion")]
    Incursion,
    #[serde(rename = "explicit-infamous")]
    Infamous,
    #[serde(rename = "explicit-essence")]
    Essence,
}

/// `ModifierInfo['generation']`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Generation {
    Prefix,
    Suffix,
}

/// `ModifierInfo`.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModifierInfo {
    #[serde(rename = "type")]
    pub mod_type: ModifierType,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub generation: Option<Generation>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mechanic: Option<ModifierMechanic>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tier: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rank: Option<f64>,
    pub tags: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub roll_incr: Option<f64>,
}

impl ModifierInfo {
    #[must_use]
    pub fn of_type(mod_type: ModifierType) -> Self {
        Self {
            mod_type,
            generation: None,
            mechanic: None,
            name: None,
            tier: None,
            rank: None,
            tags: Vec::new(),
            roll_incr: None,
        }
    }
}

/// `ParsedModifier`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ParsedModifier {
    pub info: ModifierInfo,
    pub stats: Vec<ParsedStat>,
}

/// `StatRoll`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct StatRoll {
    pub value: f64,
    pub min: f64,
    pub max: f64,
}

/// `StatSource`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct StatSource {
    pub modifier: ParsedModifier,
    pub stat: ParsedStat,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub contributes: Option<StatRoll>,
}

/// `StatCalculated`: a stat summed over the modifiers of one type.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct StatCalculated {
    #[serde(serialize_with = "ser::stat")]
    pub stat: Stat,
    #[serde(rename = "type")]
    pub mod_type: ModifierType,
    pub sources: Vec<StatSource>,
}

/// `sumStatsByModType`.
#[must_use]
pub fn sum_stats_by_mod_type(mods: &[ParsedModifier]) -> Vec<StatCalculated> {
    let mut out: Vec<StatCalculated> = Vec::new();
    for mod_a in mods {
        for stat_a in &mod_a.stats {
            if out.iter().any(|merged| {
                merged.stat.stat_ref == stat_a.stat.stat_ref
                    && merged.mod_type == mod_a.info.mod_type
            }) {
                continue;
            }
            let sources = mods
                .iter()
                .filter(|mod_b| mod_b.info.mod_type == mod_a.info.mod_type)
                .filter_map(|mod_b| {
                    let target = mod_b
                        .stats
                        .iter()
                        .find(|stat_b| stat_b.stat.stat_ref == stat_a.stat.stat_ref)?;
                    let roll = apply_incr(&mod_b.info, target)
                        .and_then(|s| s.roll)
                        .or(target.roll);
                    Some(StatSource {
                        modifier: mod_b.clone(),
                        stat: target.clone(),
                        contributes: roll.map(|r| StatRoll {
                            value: r.value,
                            min: r.min,
                            max: r.max,
                        }),
                    })
                })
                .collect();
            out.push(StatCalculated {
                stat: stat_a.stat.clone(),
                mod_type: mod_a.info.mod_type,
                sources,
            });
        }
    }
    out
}

/// `statSourcesTotal`.
#[must_use]
pub fn stat_sources_total(sources: &[StatSource], max: bool) -> Option<StatRoll> {
    if sources.iter().all(|s| s.contributes.is_none()) {
        return None;
    }
    if sources.len() == 1 {
        return sources[0].contributes;
    }
    let f = |a: f64, b: f64| if max { js::max(a, b) } else { a + b };
    let mut sum = StatRoll {
        value: 0.0,
        min: 0.0,
        max: 0.0,
    };
    for source in sources {
        // NOTE: this also sums up stats that have "flag" semantics
        let c = source.contributes.unwrap_or(StatRoll {
            value: 1.0,
            min: 1.0,
            max: 1.0,
        });
        sum.value = f(sum.value, c.value);
        sum.min = f(sum.min, c.min);
        sum.max = f(sum.max, c.max);
    }
    Some(sum)
}

/// Result of [`translate_stat_with_roll`].
#[derive(Debug, Clone, PartialEq)]
pub struct StatTranslation {
    pub string: String,
    pub negate: bool,
    pub dp: Option<bool>,
}

/// `translateStatWithRoll`.
#[must_use]
pub fn translate_stat_with_roll(calc: &StatCalculated, roll: Option<StatRoll>) -> StatTranslation {
    let matchers = &calc.stat.matchers;
    let translation = match roll {
        None => matchers
            .iter()
            .find(|m| m.value.is_none())
            .or(matchers.first()),
        Some(roll) => matchers
            .iter()
            .find(|m| m.value == Some(roll.value))
            .or_else(|| {
                #[allow(clippy::float_cmp, reason = "signs are exactly -1, 0 or 1")]
                let same_sign = js::sign(roll.min) == js::sign(roll.max);
                if same_sign {
                    matchers
                        .iter()
                        .find(|m| m.value.is_none() && m.negate == (roll.value < 0.0))
                } else {
                    matchers.iter().find(|m| m.value.is_none() && !m.negate)
                }
            })
            .or_else(|| matchers.iter().find(|m| m.value.is_none())),
    }
    .expect("stat has a matcher without value");
    let dp = roll.map(|_| {
        calc.stat.dp
            || calc.sources.iter().any(|s| {
                s.stat.stat.stat_ref == calc.stat.stat_ref && s.stat.roll.is_some_and(|r| r.dp)
            })
    });
    StatTranslation {
        string: translation.string.clone(),
        negate: translation.negate,
        dp,
    }
}

/// `parseModInfoLine`.
pub fn parse_mod_info_line(line: &str) -> Result<ModifierInfo, Thrown> {
    let inner = js::slice(line, 1, -1);
    let parts: Vec<&str> = inner.split('\u{2014}').map(str::trim).collect();
    let mod_text = parts[0];
    let x_text2 = parts.get(1).copied();
    let x_text3 = parts.get(2).copied();

    let mut info = ModifierInfo::of_type(ModifierType::Explicit);

    let eldritch = S
        .eater_implicit
        .captures(mod_text)
        .or_else(|| S.exarch_implicit.captures(mod_text));
    if let Some(m) = eldritch {
        info.mod_type = ModifierType::Implicit;
        info.mechanic = Some(ModifierMechanic::Eldritch);
        let rank = m.name("rank").map_or("", |r| r.as_str());
        let ranks = [
            S.eldritch_mod_r1,
            S.eldritch_mod_r2,
            S.eldritch_mod_r3,
            S.eldritch_mod_r4,
            S.eldritch_mod_r5,
            S.eldritch_mod_r6,
        ];
        info.rank = ranks
            .iter()
            .position(|r| *r == rank)
            .map(|i| f64::from(u8::try_from(i).unwrap_or(0) + 1));
    } else {
        let m = S
            .modifier_line
            .captures(mod_text)
            .ok_or(Thrown("Invalid regex for mod info line"))?;
        let t = m.name("type").map_or("", |t| t.as_str());
        if t == S.implicit_modifier || t == S.corrupted_implicit || t == S.vestigial_implicit {
            info.mod_type = ModifierType::Implicit;
        } else if t == S.fractured_prefix || t == S.fractured_suffix {
            info.mod_type = ModifierType::Fractured;
        } else if t == S.crafted_prefix || t == S.crafted_suffix {
            info.mod_type = ModifierType::Crafted;
        } else if t == S.rare_only_prefix || t == S.rare_only_suffix {
            info.mechanic = Some(ModifierMechanic::RareOnly);
        }

        if t == S.prefix_modifier
            || t == S.fractured_prefix
            || t == S.crafted_prefix
            || t == S.rare_only_prefix
        {
            info.generation = Some(Generation::Prefix);
        } else if t == S.suffix_modifier
            || t == S.fractured_suffix
            || t == S.crafted_suffix
            || t == S.rare_only_suffix
        {
            info.generation = Some(Generation::Suffix);
        } else if t == S.corrupted_implicit {
            info.mechanic = Some(ModifierMechanic::Corruption);
        } else if t == S.foulborn_modifier {
            info.mechanic = Some(ModifierMechanic::Foulborn);
        } else if t == S.vestigial_implicit {
            info.mechanic = Some(ModifierMechanic::Vestigial);
        }

        info.name = m.name("name").map(|n| n.as_str().to_owned());
        let num = |g: &str| {
            let v = m.name(g).map_or(f64::NAN, |v| js::number(v.as_str()));
            js::truthy(v).then_some(v)
        };
        info.tier = num("tier");
        info.rank = num("rank");
    }

    if info.mechanic.is_none()
        && let Some(name) = info.name.as_deref().filter(|n| !n.is_empty())
    {
        info.mechanic = mechanic_from_mod_name(name);
    }

    let incr_text = match (x_text3, x_text2) {
        (Some(x3), _) => Some(x3),
        (None, Some(x2)) if S.modifier_increased.is_match(x2) => Some(x2),
        _ => None,
    };
    let tags_text = x_text2.filter(|x2| incr_text != Some(*x2));
    info.tags = match tags_text {
        Some(t) if !t.is_empty() => t.split(", ").map(str::to_owned).collect(),
        _ => Vec::new(),
    };
    info.roll_incr = match incr_text {
        Some(t) if !t.is_empty() => {
            let c = S
                .modifier_increased
                .captures(t)
                .ok_or(Thrown("rollIncr does not match"))?;
            Some(js::number(c.get(1).map_or("", |g| g.as_str())))
        }
        _ => None,
    };
    Ok(info)
}

/// `isModInfoLine`.
#[must_use]
pub fn is_mod_info_line(line: &str) -> bool {
    line.starts_with('{') && line.ends_with('}')
}

/// `groupLinesByMod`: header line and stat lines of each modifier.
#[must_use]
pub fn group_lines_by_mod(lines: &[String]) -> Vec<(&str, Vec<String>)> {
    let mut out: Vec<(&str, Vec<String>)> = Vec::new();
    if lines.first().is_none_or(|l| !is_mod_info_line(l)) {
        return out;
    }
    for line in lines {
        if is_mod_info_line(line) {
            out.push((line, Vec::new()));
        } else if let Some(last) = out.last_mut() {
            last.1.push(line.clone());
        }
    }
    out
}

/// `parseModType`.
pub fn parse_mod_type(lines: &[String]) -> Result<(ModifierType, Vec<String>), Thrown> {
    let (mod_type, ending) = if lines.iter().any(|l| l.ends_with(SCOURGE_LINE)) {
        (ModifierType::Scourge, SCOURGE_LINE)
    } else if lines.iter().any(|l| l.ends_with(ENCHANT_LINE)) {
        (ModifierType::Enchant, ENCHANT_LINE)
    } else if lines.iter().any(|l| l.ends_with(IMPLICIT_LINE)) {
        (ModifierType::Implicit, IMPLICIT_LINE)
    } else {
        return Err(Thrown(
            "Expected to be used only on lines that have modifier type",
        ));
    };
    let lines = lines
        .iter()
        .map(|l| l.strip_suffix(ending).unwrap_or(l).to_owned())
        .collect();
    Ok((mod_type, lines))
}

// stat values internally stored as ints, this is the most common formatter
const DIV_BY_100: i32 = 2;

/// `applyIncr`.
#[must_use]
pub fn apply_incr(info: &ModifierInfo, parsed: &ParsedStat) -> Option<ParsedStat> {
    let roll_incr = info.roll_incr.filter(|r| js::truthy(*r))?;
    let roll = parsed.roll?;
    if roll.unscalable {
        return None;
    }
    let dp = if roll.dp { DIV_BY_100 } else { 0 };
    let mut out = parsed.clone();
    out.roll = Some(crate::stat_translations::Roll {
        unscalable: roll.unscalable,
        generation: None,
        dp: roll.dp,
        value: incr_roll(roll.value, roll_incr, dp),
        min: incr_roll(roll.min, roll_incr, dp),
        max: incr_roll(roll.max, roll_incr, dp),
    });
    Some(out)
}

/// `incrRoll`.
#[must_use]
pub fn incr_roll(value: f64, p: f64, dp: i32) -> f64 {
    let res = value + (value * p / 100.0);
    let rounding = 10f64.powi(dp);
    ((res + f64::EPSILON) * rounding).trunc() / rounding
}

fn mechanic_from_mod_name(name: &str) -> Option<ModifierMechanic> {
    use ModifierMechanic as M;
    let tables: [(&[&str], M); 11] = [
        (S.shaper_mods, M::Shaper),
        (S.elder_mods, M::Elder),
        (S.hunter_mods, M::Hunter),
        (S.warlord_mods, M::Warlord),
        (S.redeemer_mods, M::Redeemer),
        (S.crusader_mods, M::Crusader),
        (S.delve_mods, M::Delve),
        (S.veiled_mods, M::Unveiled),
        (S.incursion_mods, M::Incursion),
        (S.essence_mods, M::Essence),
        (S.infamous_mods, M::Infamous),
    ];
    tables
        .iter()
        .find(|(names, _)| names.contains(&name))
        .map(|(_, m)| *m)
}
