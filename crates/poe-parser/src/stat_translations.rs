//! Matching of stat lines against the stat database, port of
//! `renderer/src/parser/stat-translations.ts`.

use crate::Thrown;
use crate::item::{ARMOUR, HEIST_EQUIPMENT, ItemCategory, WEAPON};
use crate::js;
use crate::modifiers::ModifierType;
use crate::ser;
use poe_data::{CLIENT_STRINGS as S, Stat, StatGroup, StatGroupResolver, StatMatcher, StatOrGroup};
use serde::Serialize;

/// `ParsedStat['roll']['generation']`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum RollGeneration {
    Legacy,
    Volatile,
    Reflecting,
}

/// `ParsedStat['roll']`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Roll {
    pub unscalable: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub generation: Option<RollGeneration>,
    pub dp: bool,
    pub value: f64,
    pub min: f64,
    pub max: f64,
}

/// `ParsedStat`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ParsedStat {
    #[serde(serialize_with = "ser::stat")]
    pub stat: Stat,
    #[serde(serialize_with = "ser::matcher")]
    pub translation: StatMatcher,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub roll: Option<Roll>,
}

/// `StatString`: candidate text of a stat, one or several lines.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatString {
    pub string: String,
    pub unscalable: bool,
}

fn starts_with_paren(line: &str) -> bool {
    let t = line.trim_start();
    t.starts_with('(') || t.starts_with('（')
}

fn ends_with_paren(line: &str) -> bool {
    let t = line.trim_end();
    t.ends_with(')') || t.ends_with('）')
}

/// `linesToStatStrings`: offers `try_parse` every run of consecutive lines (shortest first),
/// skipping reminder text in parentheses. Returns the lines no run could be parsed from.
pub fn lines_to_stat_strings(
    lines: &[String],
    mut try_parse: impl FnMut(&StatString) -> Result<bool, Thrown>,
) -> Result<Vec<String>, Thrown> {
    let mut not_parsed = Vec::new();
    let mut reminder = false;
    let mut start = 0;
    while start < lines.len() {
        if starts_with_paren(&lines[start]) {
            reminder = true;
        }
        if reminder && ends_with_paren(&lines[start]) {
            reminder = false;
            start += 1;
            continue;
        }
        if reminder {
            start += 1;
            continue;
        }
        let mut parsed_end = None;
        for end in start..lines.len() {
            let mut string = lines[start..=end].join("\n");
            let unscalable = string.ends_with(S.unscalable_value);
            if unscalable {
                string.truncate(string.len() - S.unscalable_value.len());
            }
            if try_parse(&StatString { string, unscalable })? {
                parsed_end = Some(end);
                break;
            }
        }
        if let Some(end) = parsed_end {
            start = end + 1;
        } else {
            not_parsed.push(lines[start].clone());
            start += 1;
        }
    }
    not_parsed.retain(|l| !l.is_empty());
    Ok(not_parsed)
}

const PLACEHOLDER_MAP: [&[&[usize]]; 5] = [
    // 0 # -> max 0 #
    &[&[]],
    // 1 # -> max 1 #
    &[&[0], &[]],
    // 2 # -> max 2 #
    &[&[0, 1], &[0], &[1], &[]],
    // 3 # -> max 2 #
    &[&[0, 1, 2], &[1, 2], &[0, 2], &[0, 1], &[2], &[1], &[0]],
    // 4 # -> max 2 #
    &[
        &[0, 1, 2, 3],
        &[1, 2, 3],
        &[0, 2, 3],
        &[0, 1, 3],
        &[0, 1, 2],
        &[2, 3],
        &[1, 3],
        &[1, 2],
        &[0, 3],
        &[0, 2],
        &[0, 1],
    ],
];

#[derive(Debug, Clone, Copy, PartialEq)]
struct Bounds {
    min: f64,
    max: f64,
}

#[derive(Debug, Clone)]
struct Captured {
    roll: f64,
    roll_str: String,
    decimal: bool,
    bounds: Option<Bounds>,
}

struct Combination {
    stat: String,
    values: Vec<Captured>,
}

/// One match of
/// `/(?<value>(?<!\d|\))[+-]?\d+(?:\.\d+)?)(?:\((?<min>.[^)-]*)(?:-(?<max>[^)]+))?\))?/`
/// at byte `at`: (end, value, min, max).
fn match_value_at(s: &str, at: usize) -> Option<(usize, &str, Option<&str>, Option<&str>)> {
    let b = s.as_bytes();
    if at > 0 && (b[at - 1].is_ascii_digit() || b[at - 1] == b')') {
        return None;
    }
    let mut i = at;
    if matches!(b.get(i), Some(b'+' | b'-')) {
        i += 1;
    }
    let digits = b[i..].iter().take_while(|c| c.is_ascii_digit()).count();
    if digits == 0 {
        return None;
    }
    i += digits;
    if b.get(i) == Some(&b'.') {
        let frac = b[i + 1..].iter().take_while(|c| c.is_ascii_digit()).count();
        if frac > 0 {
            i += 1 + frac;
        }
    }
    let value = &s[at..i];
    // optional "(min-max)" group
    if b.get(i) == Some(&b'(') {
        let rest = &s[i + 1..];
        if let Some(first) = rest
            .chars()
            .next()
            .filter(|c| !matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}'))
        {
            let after_first = first.len_utf8();
            let min_len = after_first
                + rest[after_first..]
                    .find([')', '-'])
                    .unwrap_or(rest.len() - after_first);
            let min = &rest[..min_len];
            let tail = &rest[min_len..];
            if let Some(after_dash) = tail.strip_prefix('-')
                && let Some(close) = after_dash.find(')')
                && close > 0
            {
                let max = &after_dash[..close];
                let end = i + 1 + min_len + 1 + close + 1;
                return Some((end, value, Some(min), Some(max)));
            }
            if tail.starts_with(')') {
                let end = i + 1 + min_len + 1;
                return Some((end, value, Some(min), None));
            }
        }
    }
    Some((i, value, None, None))
}

/// `_statPlaceholderGenerator`.
fn stat_placeholder_combinations(stat: &str) -> Vec<Combination> {
    let cleaned = stat.replace("()", "").replace("(...)", "");
    let mut matches: Vec<Captured> = Vec::new();
    let mut with_placeholders = String::with_capacity(cleaned.len());
    let mut i = 0;
    while i < cleaned.len() {
        if let Some((end, value, min, max)) = match_value_at(&cleaned, i) {
            // example: Sextant "# uses remaining", legacy rolls
            let max = if min.is_some() && max.is_none() {
                min
            } else {
                max
            };
            let decimal = value.contains('.')
                || min.is_some_and(|m| m.contains('.'))
                || max.is_some_and(|m| m.contains('.'));
            let bounds = Bounds {
                min: min.map_or(f64::NAN, js::number),
                max: max.map_or(f64::NAN, js::number),
            };
            let valid = !bounds.min.is_nan() && !bounds.max.is_nan();
            if valid {
                with_placeholders.push('#');
            } else if let Some(min) = min {
                with_placeholders.push_str("#(");
                with_placeholders.push_str(min);
                with_placeholders.push('-');
                with_placeholders.push_str(max.unwrap_or("undefined"));
                with_placeholders.push(')');
            } else {
                with_placeholders.push('#');
            }
            matches.push(Captured {
                roll: js::number(value),
                roll_str: value.to_owned(),
                decimal,
                bounds: valid.then_some(bounds),
            });
            i = if end > i { end } else { i + 1 };
        } else {
            let c = cleaned[i..].chars().next().unwrap_or(' ');
            with_placeholders.push(c);
            i += c.len_utf8();
        }
    }

    let mut out = Vec::new();
    if let Some(map) = PLACEHOLDER_MAP.get(matches.len()) {
        for replacements in *map {
            let mut idx = 0usize;
            let mut replaced = String::with_capacity(with_placeholders.len());
            for c in with_placeholders.chars() {
                if c == '#' {
                    if replacements.contains(&idx) {
                        replaced.push_str(&matches[idx].roll_str);
                    } else {
                        replaced.push('#');
                    }
                    idx += 1;
                } else {
                    replaced.push(c);
                }
            }
            out.push(Combination {
                stat: replaced,
                values: matches
                    .iter()
                    .enumerate()
                    .filter(|(i, _)| !replacements.contains(i))
                    .map(|(_, m)| m.clone())
                    .collect(),
            });
        }
    }
    // fallback to exact stat text, without any placeholders
    out.push(Combination {
        stat: stat.to_owned(),
        values: Vec::new(),
    });
    out
}

/// `tryParseTranslation`.
pub fn try_parse_translation(
    stat: &StatString,
    mod_type: ModifierType,
    item_category: Option<ItemCategory>,
) -> Result<Option<ParsedStat>, Thrown> {
    for mut combination in stat_placeholder_combinations(&stat.string) {
        let single_roll = (combination.values.len() == 1).then(|| combination.values[0].roll);
        let Some((found, matcher)) =
            find_and_resolve_translation(&combination.stat, mod_type, item_category, single_roll)
        else {
            continue;
        };
        if !found.trade.ids.contains_key(mod_type.as_str()) {
            continue;
        }

        // Modifiers must be upgraded to the new values with a Divine Orb
        let mut legacy = false;

        if matcher.negate {
            for v in &mut combination.values {
                v.roll *= -1.0;
                if let Some(b) = &mut v.bounds {
                    b.min *= -1.0;
                    b.max *= -1.0;
                }
            }
        }

        if found.stat_ref == "# uses remaining" {
            let uses = combination
                .values
                .first_mut()
                .ok_or(Thrown("# uses remaining without value"))?;
            uses.bounds = Some(Bounds {
                min: 1.0,
                max: uses.bounds.map_or(uses.roll, |b| b.max),
            });
        }

        for v in &mut combination.values {
            let Some(b) = &mut v.bounds else { continue };
            if b.min > b.max {
                // legacy Modifiers can have swapped translation strings, not legacy rolls
                *b = Bounds {
                    min: b.max,
                    max: b.min,
                };
            }
            if v.roll > b.max {
                b.max = v.roll;
                legacy = true;
            }
            if v.roll < b.min {
                b.min = v.roll;
                legacy = true;
            }
        }

        if combination.values.is_empty()
            && let Some(value) = matcher.value.filter(|v| js::truthy(*v))
        {
            combination.values = vec![Captured {
                roll: value,
                roll_str: String::new(),
                decimal: false,
                bounds: Some(Bounds {
                    min: value,
                    max: value,
                }),
            }];
        }

        let values = &combination.values;
        let roll = (!values.is_empty()).then(|| {
            let rolls: Vec<f64> = values.iter().map(|v| v.roll).collect();
            let mins: Vec<f64> = values
                .iter()
                .map(|v| v.bounds.map_or(v.roll, |b| b.min))
                .collect();
            let maxs: Vec<f64> = values
                .iter()
                .map(|v| v.bounds.map_or(v.roll, |b| b.max))
                .collect();
            Roll {
                unscalable: stat.unscalable,
                generation: legacy.then_some(RollGeneration::Legacy),
                dp: found.dp || values.iter().any(|v| v.decimal),
                value: get_roll_or_minmax_avg(&rolls),
                min: get_roll_or_minmax_avg(&mins),
                max: get_roll_or_minmax_avg(&maxs),
            }
        });
        return Ok(Some(ParsedStat {
            stat: found,
            translation: matcher,
            roll,
        }));
    }
    Ok(None)
}

/// `getRollOrMinmaxAvg`.
#[must_use]
pub fn get_roll_or_minmax_avg(values: &[f64]) -> f64 {
    if values.len() == 2 {
        f64::midpoint(values[0], values[1])
    } else {
        values.first().copied().unwrap_or(f64::NAN)
    }
}

fn find_and_resolve_translation(
    match_str: &str,
    mod_type: ModifierType,
    item_category: Option<ItemCategory>,
    roll: Option<f64>,
) -> Option<(Stat, StatMatcher)> {
    let stat = match poe_data::stat_by_match_str_v2(match_str)? {
        StatOrGroup::Stat(stat) => *stat,
        StatOrGroup::Group(group) => {
            resolve_translation(group, match_str, mod_type, item_category, roll)?
        }
    };
    let matcher = stat
        .matchers
        .iter()
        .find(|m| m.string == match_str || m.advanced.as_deref() == Some(match_str))?
        .clone();
    Some((stat, matcher))
}

/// `_resolveTranslation`.
#[must_use]
pub fn resolve_translation(
    group: StatGroup,
    match_str: &str,
    mod_type: ModifierType,
    item_category: Option<ItemCategory>,
    roll: Option<f64>,
) -> Option<Stat> {
    let StatGroup { resolve, mut stats } = group;
    if let StatGroupResolver::Select { test } = &resolve {
        // give priority to exact match, then fallback to any match (if it exists at all)
        let idx = test
            .iter()
            .position(|e| {
                e.as_deref()
                    .is_some_and(|e| test_item_category(item_category, e))
            })
            .or_else(|| test.iter().position(Option::is_none))?;
        return (idx < stats.len()).then(|| stats.swap_remove(idx));
    }

    let on_trade: Vec<usize> = (0..stats.len())
        .filter(|&i| stats[i].trade.ids.contains_key(mod_type.as_str()))
        .collect();
    if on_trade.len() == 1 {
        return Some(stats.swap_remove(on_trade[0]));
    }

    let kind_index = |kind: &[String], k: &str| kind.iter().position(|x| x == k);
    match resolve {
        StatGroupResolver::TrivialMerge => {
            let with_match: Vec<usize> = if match_str.is_empty() {
                on_trade
            } else {
                on_trade
                    .into_iter()
                    .filter(|&i| stats[i].has_matcher(match_str))
                    .collect()
            };
            let (&first, rest) = with_match.split_first()?;
            let mut merged = stats[first].clone();
            for &i in rest {
                merge_trade_ids_into(&mut merged, &stats[i], None);
            }
            Some(merged)
        }
        StatGroupResolver::PercentMerge { kind } => {
            let pct = kind_index(&kind, "percent")?;
            let roll100 = stats[pct]
                .matchers
                .iter()
                .find(|m| m.string == match_str || m.advanced.as_deref() == Some(match_str))
                .is_some_and(|m| m.value == Some(100.0));
            if roll100 {
                let other = stats[kind_index(&kind, "value")?].clone();
                let flag = other.matchers.len() == 1 && !other.matchers[0].string.contains('#');
                let mut pct_stat = stats.swap_remove(pct);
                let prefix = if flag {
                    "{empty_if_100}"
                } else {
                    "{div_by_100}"
                };
                merge_trade_ids_into(&mut pct_stat, &other, Some(prefix));
                return Some(pct_stat);
            }
            stats.into_iter().find(|s| s.has_matcher(match_str))
        }
        StatGroupResolver::FlagMerge { kind } => {
            let roll = roll?;
            let flag = stats[kind_index(&kind, "flag")?].clone();
            let mut val = stats.swap_remove(kind_index(&kind, "value")?);
            let flag_roll = flag.matchers.first().and_then(|m| m.value);
            if flag_roll == Some(roll) {
                merge_trade_ids_into(&mut val, &flag, Some("{empty}"));
            }
            Some(val)
        }
        StatGroupResolver::Select { .. } => None,
    }
}

fn merge_trade_ids_into(dest: &mut Stat, source: &Stat, prefix: Option<&str>) {
    for (mod_type, ids) in &source.trade.ids {
        let Some(first) = ids.first() else { continue };
        let trade_id = format!("{}{first}", prefix.unwrap_or(""));
        let dest_ids = dest.trade.ids.entry(mod_type.clone()).or_default();
        if !dest_ids.contains(&trade_id) {
            dest_ids.push(trade_id);
        }
    }
}

fn test_item_category(actual: Option<ItemCategory>, expected: &str) -> bool {
    let Some(actual) = actual else { return false };
    match expected {
        "WEAPON" => WEAPON.contains(&actual),
        "ARMOUR" => ARMOUR.contains(&actual),
        "HEIST_EQUIPMENT" => HEIST_EQUIPMENT.contains(&actual),
        _ => expected == actual.as_str(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn placeholders_follow_apt() {
        let c = stat_placeholder_combinations("+68(60-69) to maximum Life");
        assert_eq!(c[0].stat, "+68 to maximum Life");
        assert_eq!(c[1].stat, "# to maximum Life");
        assert_eq!(
            c[1].values[0].bounds,
            Some(Bounds {
                min: 60.0,
                max: 69.0
            })
        );
        let c =
            stat_placeholder_combinations("Players have -11(-12--9)% to all maximum Resistances");
        assert_eq!(c[1].stat, "Players have #% to all maximum Resistances");
        assert_eq!(
            c[1].values[0].bounds,
            Some(Bounds {
                min: -12.0,
                max: -9.0
            })
        );
        // digits right after a digit or ')' are not values
        let c = stat_placeholder_combinations("Adds 1-2 Damage");
        assert_eq!(c.last().map(|c| c.stat.as_str()), Some("Adds 1-2 Damage"));
    }
}
