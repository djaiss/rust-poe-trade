//! Port of `filters/pseudo/mercenary.ts` (Mercenary Warrant).
//!
//! `stat.mercenary` and the build's skills are kept as raw JSON by `poe-data`.

use super::item_property::{Prop, prop_to_filter};
use super::utils::{find_and_resolve_by_ref, meta_not_filter};
use crate::filters::types::{
    FilterGroup, FilterOrGroup, FilterTag, FilterTagExtra, GroupKind, MercenaryInfo, OptionValue,
    StatFilter,
};
use poe_data::Stat;
use poe_parser::modifiers::{ModifierInfo, ModifierType, ParsedModifier, StatRoll, StatSource};
use poe_parser::stat_translations::ParsedStat;
use poe_parser::{ItemCategory, ParsedItem, Thrown};
use serde_json::Value;

struct BuildRule {
    build: &'static str,
    bad_skills: &'static [&'static str],
}

const BUILD_RULES: &[BuildRule] = &[
    BuildRule {
        build: "Kineticist",
        bad_skills: &["Kinetic Bolt"],
    },
    BuildRule {
        build: "Manyshot",
        bad_skills: &["Icicle Rain"],
    },
    BuildRule {
        build: "Combatant",
        bad_skills: &["Wild Strike", "Spectral Helix"],
    },
];

/// `SearchMode`.
pub const SEARCH_MODE_REQUIRED: f64 = 1.0;

fn merc(stat: &Stat) -> Result<&Value, Thrown> {
    stat.mercenary
        .as_ref()
        .ok_or(Thrown("not a mercenary stat"))
}

fn field<'a>(stat: &'a Stat, name: &str) -> Result<Option<&'a Value>, Thrown> {
    Ok(merc(stat)?.get(name).filter(|v| !v.is_null()))
}

fn json_truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|n| n != 0.0 && !n.is_nan()),
        Value::String(s) => !s.is_empty(),
        _ => true,
    }
}

fn tier(stat: &Stat) -> Result<f64, Thrown> {
    Ok(field(stat, "tier")?
        .and_then(Value::as_f64)
        .unwrap_or(f64::NAN))
}

fn canonical(stat: &Stat) -> Result<Option<&str>, Thrown> {
    Ok(field(stat, "canonical")?
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty()))
}

fn is_last_of_family(stat: &Stat) -> bool {
    stat.mod_family
        .as_ref()
        .and_then(|f| f.last())
        .is_some_and(|last| *last == stat.stat_ref)
}

fn pseudo_ids(stat: &Stat) -> Option<Vec<String>> {
    stat.trade.ids.get(ModifierType::Pseudo.as_str()).cloned()
}

fn find_gem_by_ref(name: &str) -> Result<Stat, Thrown> {
    find_and_resolve_by_ref(
        name,
        ModifierType::Pseudo,
        Some(ItemCategory::MercenaryWarrant),
    )
}

/// `encodeFamilyToSource`: APT leaves `info`, `stat` and translations `undefined`; here they are
/// filled with the family's first stat so the type stays complete.
fn encode_family_to_source(family: &[Stat]) -> Result<StatSource, Thrown> {
    let parsed = |s: &Stat| -> Result<ParsedStat, Thrown> {
        Ok(ParsedStat {
            stat: s.clone(),
            translation: s
                .matchers
                .first()
                .cloned()
                .ok_or(Thrown("stat without matcher"))?,
            roll: None,
        })
    };
    Ok(StatSource {
        modifier: ParsedModifier {
            info: ModifierInfo::of_type(ModifierType::Pseudo),
            stats: family.iter().map(parsed).collect::<Result<_, _>>()?,
        },
        stat: parsed(family.first().ok_or(Thrown("empty family"))?)?,
        contributes: None,
    })
}

/// `decodeFamilyFromSource`.
#[must_use]
pub fn decode_family_from_source(source: &StatSource) -> Vec<&Stat> {
    source.modifier.stats.iter().map(|s| &s.stat).collect()
}

fn skill_to_filter(
    stat: &Stat,
    skill_type: &str,
    disabled: bool,
    bad_skills: &[&str],
) -> Result<StatFilter, Thrown> {
    let tag = match skill_type {
        "primary" => FilterTagExtra::MercenaryPrimary,
        "secondary" => FilterTagExtra::MercenarySecondary,
        _ => FilterTagExtra::MercenaryUtility,
    };
    let mut filter = StatFilter::new(
        pseudo_ids(stat),
        stat.stat_ref.clone(),
        stat.matchers
            .first()
            .map(|m| m.string.clone())
            .unwrap_or_default(),
        FilterTag::Extra(tag),
        disabled,
    );
    filter.mercenary = Some(MercenaryInfo {
        icon: field(stat, "icon")?
            .and_then(Value::as_str)
            .map(str::to_owned),
        tier: None,
        max_tier: None,
    });
    if bad_skills.contains(&stat.stat_ref.as_str()) {
        filter.tag = FilterTag::BRICK;
    }
    Ok(filter)
}

/// `createMercenaryFilters`.
///
/// # Errors
///
/// Where APT's code would throw.
#[allow(
    clippy::too_many_lines,
    reason = "straight port of APT's createMercenaryFilters"
)]
pub fn create_mercenary_filters(item: &ParsedItem) -> Result<Vec<FilterOrGroup>, Thrown> {
    let build = item
        .mercenary_build
        .as_ref()
        .ok_or(Thrown("no mercenary build"))?;
    let bad_skills = BUILD_RULES
        .iter()
        .find(|r| r.build == build.ref_name)
        .map_or(&[][..], |r| r.bad_skills);
    let build_skills: Vec<(&str, &str)> = build
        .mercenary_build
        .as_ref()
        .and_then(|b| b.get("skills"))
        .and_then(Value::as_array)
        .ok_or(Thrown("mercenary build without skills"))?
        .iter()
        .map(|s| {
            (
                s.get("name").and_then(Value::as_str).unwrap_or_default(),
                s.get("type").and_then(Value::as_str).unwrap_or_default(),
            )
        })
        .collect();
    let skills = item
        .mercenary_skills
        .as_ref()
        .ok_or(Thrown("no mercenary skills"))?;

    let mut out = Vec::new();
    for group in skills {
        let (skill, raw_supports) = group.split_first().ok_or(Thrown("empty skill group"))?;
        let mut supports = Vec::new();
        for support in raw_supports {
            let synthetic = field(&support.stat, "syntheticFamily")?.is_some_and(json_truthy);
            #[allow(clippy::float_cmp, reason = "tiers are small integers")]
            if !synthetic || tier(&support.stat)? == 3.0 {
                supports.push(support);
            }
        }

        let skill_type = build_skills
            .iter()
            .find(|(name, _)| *name == skill.stat.stat_ref)
            .map(|(_, t)| *t)
            .ok_or(Thrown("skill not in build"))?;
        let mut skill_filter = skill_to_filter(&skill.stat, skill_type, true, bad_skills)?;

        if supports.is_empty() {
            if skill_type == "primary" && raw_supports.is_empty() {
                skill_filter.hidden = Some("filters.mercenary_primary_no_support".to_owned());
            }
            out.push(FilterOrGroup::Filter(skill_filter));
            continue;
        }

        let mut filter_group = FilterGroup {
            group: GroupKind::Mercenary,
            expanded: false,
            meta: skill_filter,
            stats: Vec::new(),
        };

        // bitwise AND changes tier 4 to 0, so it goes at the very end
        #[allow(
            clippy::cast_possible_truncation,
            reason = "JS bitwise operators work on i32"
        )]
        let tier_key = |s: &ParsedStat| tier(&s.stat).map(|t| (t as i32) & 0x3);
        let mut keyed = supports
            .into_iter()
            .map(|s| Ok((tier_key(s)?, s)))
            .collect::<Result<Vec<_>, Thrown>>()?;
        keyed.sort_by(|(a, _), (b, _)| b.cmp(a));
        let supports: Vec<&ParsedStat> = keyed.into_iter().map(|(_, s)| s).collect();

        let mut possible_supports: Vec<Vec<Stat>> = Vec::new();
        for family_name in field(&skill.stat, "supports")?
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
        {
            let family_stat = find_gem_by_ref(family_name)?;
            if let Some(family) = &family_stat.mod_family {
                possible_supports.push(
                    family
                        .iter()
                        .map(|n| find_gem_by_ref(n))
                        .collect::<Result<_, _>>()?,
                );
            } else {
                possible_supports.push(vec![family_stat]);
            }
        }

        let full = supports.len() == 5 && !possible_supports.is_empty();
        if full {
            let mut tier3_count = 0u32;
            for s in &supports {
                if tier(&s.stat)? >= 3.0 || is_last_of_family(&s.stat) {
                    tier3_count += 1;
                }
            }
            let sources = possible_supports
                .iter()
                .map(|f| encode_family_to_source(f))
                .collect::<Result<_, _>>()?;
            filter_group.stats.push(prop_to_filter(
                Prop {
                    sources,
                    disabled: Some(true),
                    ..Prop::new(
                        "6-Link",
                        "item.mercenary_6link",
                        Some(StatRoll {
                            value: f64::from(tier3_count),
                            min: 0.0,
                            max: 5.0,
                        }),
                    )
                },
                item,
                0.0,
            )?);
        }

        for support in &supports {
            let t = tier(&support.stat)?;
            #[allow(clippy::float_cmp, reason = "tiers are small integers")]
            let trade_id = match &support.stat.mod_family {
                Some(family) if t != 3.0 => {
                    let mut ids = Vec::new();
                    for r in family {
                        let family_stat = find_gem_by_ref(r)?;
                        if tier(&family_stat)? >= t {
                            ids.extend(pseudo_ids(&family_stat).into_iter().flatten());
                        }
                    }
                    Some(ids)
                }
                _ => pseudo_ids(&support.stat),
            };
            let canon = match canonical(&support.stat)? {
                Some(c) => find_gem_by_ref(c)?,
                None => support.stat.clone(),
            };
            let mut filter = StatFilter::new(
                trade_id,
                canon.stat_ref.clone(),
                canon
                    .matchers
                    .first()
                    .map(|m| m.string.clone())
                    .unwrap_or_default(),
                FilterTag::Extra(FilterTagExtra::MercenarySupport),
                true,
            );
            filter.mercenary = Some(MercenaryInfo {
                icon: None,
                tier: Some(t),
                max_tier: Some(t >= 3.0 || is_last_of_family(&support.stat)),
            });
            filter.option = Some(OptionValue {
                value: SEARCH_MODE_REQUIRED,
            });
            filter_group.stats.push(filter);
        }

        if full {
            for family in &possible_supports {
                let head = &family[0];
                let linked = if let Some(canon) = canonical(head)? {
                    let mut any = false;
                    for s in raw_supports {
                        if canonical(&s.stat)? == Some(canon) {
                            any = true;
                            break;
                        }
                    }
                    any
                } else {
                    raw_supports
                        .iter()
                        .any(|s| s.stat.stat_ref == head.stat_ref)
                };
                if linked {
                    continue;
                }
                let canon_stat = match canonical(head)? {
                    Some(c) => family
                        .iter()
                        .find(|s| s.stat_ref == c)
                        .ok_or(Thrown("canonical stat not in family"))?,
                    None => head,
                };
                let mut filter = StatFilter::new(
                    Some(
                        family
                            .iter()
                            .flat_map(|s| pseudo_ids(s).into_iter().flatten())
                            .collect(),
                    ),
                    canon_stat.stat_ref.clone(),
                    canon_stat
                        .matchers
                        .first()
                        .map(|m| m.string.clone())
                        .unwrap_or_default(),
                    FilterTag::Extra(FilterTagExtra::MercenarySupport),
                    true,
                );
                filter.not = true;
                filter_group.stats.push(filter);
            }
        }

        out.push(FilterOrGroup::Group(filter_group));
    }

    let mut not_group = FilterGroup {
        group: GroupKind::Not,
        expanded: false,
        meta: meta_not_filter(true),
        stats: Vec::new(),
    };
    for (name, skill_type) in &build_skills {
        if skills
            .iter()
            .any(|g| g.first().is_some_and(|s| s.stat.stat_ref == *name))
        {
            continue;
        }
        let mut filter = skill_to_filter(&find_gem_by_ref(name)?, skill_type, true, bad_skills)?;
        if filter.tag == FilterTag::BRICK {
            filter.disabled = false;
        }
        not_group.stats.push(filter);
    }
    if not_group.stats.iter().any(|s| !s.disabled) {
        not_group.meta.disabled = false;
    }
    out.push(FilterOrGroup::Group(not_group));

    Ok(out)
}
