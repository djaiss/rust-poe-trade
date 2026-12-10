//! Pseudo stats and item-specific rules, port of `filters/pseudo/`.

pub mod anointments;
pub mod atzoatl;
pub mod flasks;
pub mod heist;
pub mod item_property;
pub mod maps;
pub mod mercenary;
pub mod reflection;
pub mod timeless;
pub mod utils;

use super::stat_filters::{Ctx, calculated_stat_to_filter};
use super::types::StatFilter;
use poe_parser::modifiers::{ModifierType, StatCalculated, StatRoll, StatSource};
use poe_parser::{ItemRarity, Thrown};
use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::sync::LazyLock;

struct RuleStat {
    stat_ref: &'static str,
    multiplier: Option<f64>,
    required: bool,
    keep: bool,
}

fn s(stat_ref: &'static str) -> RuleStat {
    RuleStat {
        stat_ref,
        multiplier: None,
        required: false,
        keep: false,
    }
}

fn req(stat_ref: &'static str) -> RuleStat {
    RuleStat {
        required: true,
        ..s(stat_ref)
    }
}

struct PseudoRule {
    group: Option<&'static str>,
    pseudo: &'static str,
    disabled: Option<bool>,
    replaces: Option<&'static str>,
    stats: Vec<RuleStat>,
    mutate: Option<fn(&mut StatFilter)>,
}

fn rule(pseudo: &'static str, stats: Vec<RuleStat>) -> PseudoRule {
    PseudoRule {
        group: None,
        pseudo,
        disabled: None,
        replaces: None,
        stats,
        mutate: None,
    }
}

struct ResInfo {
    stat_ref: &'static str,
    elements: &'static [&'static str],
    chaos: bool,
}

const RESISTANCES_INFO: &[ResInfo] = &[
    ResInfo {
        stat_ref: "+#% to All Resistances",
        elements: &["fire", "cold", "lightning"],
        chaos: true,
    },
    ResInfo {
        stat_ref: "+#% to all Elemental Resistances",
        elements: &["fire", "cold", "lightning"],
        chaos: false,
    },
    ResInfo {
        stat_ref: "+#% to Fire Resistance",
        elements: &["fire"],
        chaos: false,
    },
    ResInfo {
        stat_ref: "+#% to Cold Resistance",
        elements: &["cold"],
        chaos: false,
    },
    ResInfo {
        stat_ref: "+#% to Lightning Resistance",
        elements: &["lightning"],
        chaos: false,
    },
    ResInfo {
        stat_ref: "+#% to Fire and Lightning Resistances",
        elements: &["fire", "lightning"],
        chaos: false,
    },
    ResInfo {
        stat_ref: "+#% to Fire and Cold Resistances",
        elements: &["fire", "cold"],
        chaos: false,
    },
    ResInfo {
        stat_ref: "+#% to Cold and Lightning Resistances",
        elements: &["cold", "lightning"],
        chaos: false,
    },
    ResInfo {
        stat_ref: "+#% to Chaos Resistance",
        elements: &[],
        chaos: true,
    },
    ResInfo {
        stat_ref: "+#% to Fire and Chaos Resistances",
        elements: &["fire"],
        chaos: true,
    },
    ResInfo {
        stat_ref: "+#% to Cold and Chaos Resistances",
        elements: &["cold"],
        chaos: true,
    },
    ResInfo {
        stat_ref: "+#% to Lightning and Chaos Resistances",
        elements: &["lightning"],
        chaos: true,
    },
];

const ATTRIBUTES_INFO: &[(&str, &[&str])] = &[
    ("+# to all Attributes", &["str", "dex", "int"]),
    ("+# to Strength", &["str"]),
    ("+# to Dexterity", &["dex"]),
    ("+# to Intelligence", &["int"]),
    ("+# to Strength and Intelligence", &["str", "int"]),
    ("+# to Strength and Dexterity", &["str", "dex"]),
    ("+# to Dexterity and Intelligence", &["dex", "int"]),
];

fn element_rule(pseudo: &'static str, element: &str) -> PseudoRule {
    PseudoRule {
        group: Some("to_x_ele_res"),
        ..rule(
            pseudo,
            RESISTANCES_INFO
                .iter()
                .filter(|i| i.elements.contains(&element))
                .map(|i| RuleStat {
                    keep: i.elements.len() > 1 || i.chaos,
                    ..s(i.stat_ref)
                })
                .collect(),
        )
    }
}

fn attribute_rule(pseudo: &'static str, attr: &str) -> PseudoRule {
    PseudoRule {
        group: Some("to_x_attr"),
        ..rule(
            pseudo,
            ATTRIBUTES_INFO
                .iter()
                .filter(|(_, a)| a.contains(&attr))
                .map(|(r, a)| RuleStat {
                    keep: a.len() > 1,
                    ..s(r)
                })
                .collect(),
        )
    }
}

fn with_attr(required: &'static str, attr: &str) -> Vec<RuleStat> {
    let mut stats = vec![req(required)];
    stats.extend(
        ATTRIBUTES_INFO
            .iter()
            .filter(|(_, a)| a.contains(&attr))
            .map(|(r, _)| RuleStat {
                multiplier: Some(5.0 / 10.0),
                keep: true,
                ..s(r)
            }),
    );
    stats
}

fn grouped(
    group: Option<&'static str>,
    replaces: Option<&'static str>,
    r: PseudoRule,
) -> PseudoRule {
    PseudoRule {
        group,
        replaces,
        ..r
    }
}

fn chaos_mutate(filter: &mut StatFilter) {
    if filter.sources.len() == 1
        && filter.sources[0].modifier.info.mod_type == ModifierType::Crafted
    {
        filter.hidden = Some("filters.hide_crafted_chaos".to_owned());
    } else {
        filter.disabled = false;
    }
}

#[allow(clippy::too_many_lines, reason = "APT's rule table")]
fn pseudo_rules() -> Vec<PseudoRule> {
    vec![
        PseudoRule {
            disabled: Some(false),
            ..rule(
                "+#% total Elemental Resistance",
                RESISTANCES_INFO
                    .iter()
                    .filter(|i| !i.elements.is_empty())
                    .map(|i| RuleStat {
                        multiplier: Some(f64::from(u8::try_from(i.elements.len()).unwrap_or(0))),
                        keep: i.chaos,
                        ..s(i.stat_ref)
                    })
                    .collect(),
            )
        },
        element_rule("+#% total to Fire Resistance", "fire"),
        element_rule("+#% total to Cold Resistance", "cold"),
        element_rule("+#% total to Lightning Resistance", "lightning"),
        PseudoRule {
            mutate: Some(chaos_mutate),
            ..rule(
                "+#% total to Chaos Resistance",
                RESISTANCES_INFO
                    .iter()
                    .filter(|i| i.chaos)
                    .map(|i| RuleStat {
                        keep: !i.elements.is_empty(),
                        ..s(i.stat_ref)
                    })
                    .collect(),
            )
        },
        grouped(
            Some("to_all_attrs"),
            None,
            // NOTE: not including other sources from `ATTRIBUTES_INFO`
            rule(
                "+# total to all Attributes",
                vec![s("+# to all Attributes")],
            ),
        ),
        attribute_rule("+# total to Strength", "str"),
        attribute_rule("+# total to Dexterity", "dex"),
        attribute_rule("+# total to Intelligence", "int"),
        PseudoRule {
            disabled: Some(false),
            ..rule(
                "+# total maximum Life",
                with_attr("+# to maximum Life", "str"),
            )
        },
        rule(
            "+# total maximum Mana",
            with_attr("+# to maximum Mana", "int"),
        ),
        rule(
            "#% total increased maximum Energy Shield",
            vec![s("#% increased maximum Energy Shield")],
        ),
        rule(
            "+# total maximum Energy Shield",
            vec![s("+# to maximum Energy Shield")],
        ),
        rule(
            "+#% total Attack Speed",
            vec![s("#% increased Attack Speed")],
        ),
        rule("+#% total Cast Speed", vec![s("#% increased Cast Speed")]),
        rule(
            "#% increased Movement Speed",
            vec![s("#% increased Movement Speed")],
        ),
        rule(
            "#% total increased Physical Damage",
            vec![s("#% increased Global Physical Damage")],
        ),
        grouped(
            Some("global_crit_chance"),
            None,
            rule(
                "+#% Global Critical Strike Chance",
                vec![s("#% increased Global Critical Strike Chance")],
            ),
        ),
        grouped(
            None,
            Some("global_crit_chance"),
            rule(
                "+#% total Critical Strike Chance for Spells",
                vec![
                    req("#% increased Spell Critical Strike Chance"),
                    s("#% increased Global Critical Strike Chance"),
                ],
            ),
        ),
        rule(
            "+#% Global Critical Strike Multiplier",
            vec![s("+#% to Global Critical Strike Multiplier")],
        ),
        grouped(
            Some("incr_ele_dmg"),
            None,
            rule(
                "#% increased Elemental Damage",
                vec![s("#% increased Elemental Damage")],
            ),
        ),
        grouped(
            None,
            Some("incr_ele_dmg"),
            rule(
                "#% increased Lightning Damage",
                vec![
                    req("#% increased Lightning Damage"),
                    s("#% increased Elemental Damage"),
                ],
            ),
        ),
        grouped(
            None,
            Some("incr_ele_dmg"),
            rule(
                "#% increased Cold Damage",
                vec![
                    req("#% increased Cold Damage"),
                    s("#% increased Elemental Damage"),
                ],
            ),
        ),
        grouped(
            Some("incr_fire_dmg"),
            Some("incr_ele_dmg"),
            rule(
                "#% increased Fire Damage",
                vec![
                    req("#% increased Fire Damage"),
                    s("#% increased Elemental Damage"),
                ],
            ),
        ),
        grouped(
            Some("incr_spell_dmg"),
            None,
            rule(
                "#% increased Spell Damage",
                vec![s("#% increased Spell Damage")],
            ),
        ),
        grouped(
            None,
            Some("incr_spell_dmg"),
            rule(
                "#% increased Lightning Spell Damage",
                vec![
                    req("#% increased Lightning Spell Damage"),
                    s("#% increased Spell Damage"),
                ],
            ),
        ),
        grouped(
            None,
            Some("incr_spell_dmg"),
            rule(
                "#% increased Cold Spell Damage",
                vec![
                    req("#% increased Cold Spell Damage"),
                    s("#% increased Spell Damage"),
                ],
            ),
        ),
        grouped(
            None,
            Some("incr_spell_dmg"),
            rule(
                "#% increased Fire Spell Damage",
                vec![
                    req("#% increased Fire Spell Damage"),
                    s("#% increased Spell Damage"),
                ],
            ),
        ),
        grouped(
            None,
            Some("incr_ele_dmg"),
            rule(
                "#% increased Elemental Damage with Attack Skills",
                vec![
                    req("#% increased Elemental Damage with Attack Skills"),
                    s("#% increased Elemental Damage"),
                ],
            ),
        ),
        grouped(
            None,
            Some("incr_fire_dmg"),
            rule(
                "#% increased Burning Damage",
                vec![
                    req("#% increased Burning Damage"),
                    s("#% increased Fire Damage"),
                    s("#% increased Elemental Damage"),
                ],
            ),
        ),
        rule(
            "# Life Regenerated per Second",
            vec![s("Regenerate # Life per second")],
        ),
        rule(
            "#% of Life Regenerated per Second",
            vec![s("Regenerate #% of Life per second")],
        ),
        rule(
            "#% of Physical Attack Damage Leeched as Life",
            vec![s("#% of Physical Attack Damage Leeched as Life")],
        ),
        rule(
            "#% of Physical Attack Damage Leeched as Mana",
            vec![s("#% of Physical Attack Damage Leeched as Mana")],
        ),
        rule(
            "#% increased Mana Regeneration Rate",
            vec![s("#% increased Mana Regeneration Rate")],
        ),
    ]
}

static PSEUDO_RULES: LazyLock<Vec<PseudoRule>> = LazyLock::new(pseudo_rules);

fn scaled(c: StatRoll, multi: f64) -> StatRoll {
    StatRoll {
        value: c.value * multi,
        min: c.min * multi,
        max: c.max * multi,
    }
}

fn roll_value(ctx: &Ctx<'_>, uid: u64) -> Result<f64, Thrown> {
    ctx.filters
        .iter()
        .find(|f| f.uid == uid)
        .and_then(|f| f.roll.as_ref())
        .map(|r| r.value)
        .ok_or(Thrown("pseudo filter without roll"))
}

fn set_hidden(ctx: &mut Ctx<'_>, uid: u64, hidden: &str) {
    if let Some(f) = ctx.filters.iter_mut().find(|f| f.uid == uid) {
        f.hidden = Some(hidden.to_owned());
    }
}

/// Sorts filter ids by roll value, highest first (`(a, b) => b.roll.value - a.roll.value`).
fn sort_by_roll_desc(ctx: &Ctx<'_>, uids: &mut [u64]) -> Result<(), Thrown> {
    let mut keyed = uids
        .iter()
        .map(|&u| Ok((u, roll_value(ctx, u)?)))
        .collect::<Result<Vec<_>, Thrown>>()?;
    keyed.sort_by(|(_, a), (_, b)| {
        let d = b - a;
        if d > 0.0 {
            Ordering::Greater
        } else if d < 0.0 {
            Ordering::Less
        } else {
            Ordering::Equal
        }
    });
    for (slot, (u, _)) in uids.iter_mut().zip(keyed) {
        *slot = u;
    }
    Ok(())
}

/// `filterPseudo`.
///
/// # Errors
///
/// Where APT's code would throw.
#[allow(clippy::too_many_lines, reason = "straight port of APT's filterPseudo")]
pub fn filter_pseudo(ctx: &mut Ctx<'_>) -> Result<(), Thrown> {
    let mut filter_by_group: BTreeMap<&str, Vec<u64>> = BTreeMap::new();
    let mut applied: Vec<&PseudoRule> = Vec::new();
    let item = ctx.item;

    'rules: for rule in PSEUDO_RULES.iter() {
        let mut sources: Vec<StatSource> = Vec::new();
        for calc in &ctx.stats_by_type {
            let Some(info) = rule.stats.iter().find(|i| i.stat_ref == calc.stat.stat_ref) else {
                continue;
            };
            let multi = info.multiplier.unwrap_or(1.0);
            for source in &calc.sources {
                let c = source
                    .contributes
                    .ok_or(Thrown("pseudo source without contribution"))?;
                sources.push(StatSource {
                    contributes: Some(scaled(c, multi)),
                    ..source.clone()
                });
            }
        }
        if sources.is_empty() {
            continue;
        }

        for stat in rule.stats.iter().filter(|s| s.required) {
            if !sources
                .iter()
                .any(|s| s.stat.stat.stat_ref == stat.stat_ref)
            {
                continue 'rules;
            }
        }

        if item.rarity == Some(ItemRarity::Unique) {
            if item.is_corrupted.is_some() {
                if sources.len() < 2 {
                    continue;
                }
            } else {
                let explicit = sources
                    .iter()
                    .filter(|s| s.modifier.info.mod_type == ModifierType::Explicit)
                    .count();
                if explicit < 2 {
                    continue;
                }
            }
        }

        let pseudo = utils::pseudo_stat(rule.pseudo)?;
        let mut filter = calculated_stat_to_filter(
            &StatCalculated {
                stat: pseudo,
                mod_type: ModifierType::Pseudo,
                sources,
            },
            ctx.search_in_range,
            item,
        )?;
        filter.disabled = rule.disabled.unwrap_or(true);
        if let Some(mutate) = rule.mutate {
            mutate(&mut filter);
        }

        let uid = filter.uid;
        ctx.filters.push(filter);
        applied.push(rule);

        if let Some(replaced) = rule.replaces.and_then(|r| filter_by_group.get(r)) {
            ctx.filters.retain(|f| !replaced.contains(&f.uid));
        }
        if let Some(group) = rule.group {
            filter_by_group.entry(group).or_default().push(uid);
        }
    }

    let unique = item.rarity == Some(ItemRarity::Unique);
    ctx.stats_by_type.retain(|m| {
        !applied.iter().any(|rule| {
            rule.stats
                .iter()
                .any(|s| m.stat.stat_ref == s.stat_ref && (!s.keep || !unique))
        })
    });

    if let Some(res) = filter_by_group.get("to_x_ele_res") {
        let mut res = res.clone();
        sort_by_roll_desc(ctx, &mut res)?;
        let first = res.first().map(|&u| roll_value(ctx, u)).transpose()?;
        let second = res.get(1).map(|&u| roll_value(ctx, u)).transpose()?;
        #[allow(clippy::float_cmp, reason = "APT compares the totals exactly")]
        let tie = first.is_some() && first == second;
        let max = if tie { None } else { res.first().copied() };
        if let Some(max) = max {
            set_hidden(ctx, max, "filters.hide_ele_res");
        }
        ctx.filters
            .retain(|f| !res.contains(&f.uid) || Some(f.uid) == max);
    }

    if let Some(attrs) = filter_by_group.get("to_x_attr") {
        let mut attrs = attrs.clone();
        sort_by_roll_desc(ctx, &mut attrs)?;
        if attrs.len() == 3 {
            let values = attrs
                .iter()
                .map(|&u| roll_value(ctx, u))
                .collect::<Result<Vec<_>, _>>()?;
            let to_all = filter_by_group.get("to_all_attrs");
            #[allow(clippy::float_cmp, reason = "APT compares the totals exactly")]
            let all_equal = values.iter().all(|v| *v == values[0]);
            if all_equal && to_all.is_some() {
                ctx.filters.retain(|f| !attrs.contains(&f.uid));
            } else {
                if let Some(to_all) = to_all {
                    ctx.filters.retain(|f| !to_all.contains(&f.uid));
                }
                if values[2] / values[0] < 0.3 {
                    #[allow(clippy::float_cmp, reason = "APT compares the totals exactly")]
                    let same = values[1] == values[2];
                    if same {
                        set_hidden(ctx, attrs[1], "hide_attr_same_2nd_n_3rd");
                        set_hidden(ctx, attrs[2], "hide_attr_same_2nd_n_3rd");
                    } else {
                        set_hidden(ctx, attrs[2], "hide_attr_smallest_total");
                    }
                }
            }
        }
    }
    Ok(())
}
