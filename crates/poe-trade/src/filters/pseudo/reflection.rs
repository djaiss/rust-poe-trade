//! Port of `filters/pseudo/reflection-rules.ts` (Mirrored Tablet).

use crate::filters::types::StatFilter;
use poe_parser::Thrown;

struct Rule {
    stat_ref: &'static str,
    disabled: Option<bool>,
    any_difficulty: bool,
}

const fn r(stat_ref: &'static str, disabled: Option<bool>, any_difficulty: bool) -> Rule {
    Rule {
        stat_ref,
        disabled,
        any_difficulty,
    }
}

const RULES: &[Rule] = &[
    r("Reflection of the Breachlord (Difficulty #)", None, false),
    r("Reflection of Delirium (Difficulty #)", None, true),
    r("Reflection of Tyranny (Difficulty #)", None, false),
    r("Reflection of the Trove (Difficulty #)", None, false),
    r("Reflection of Thralldom (Difficulty #)", None, false),
    r("Reflection of Phaaryl (Difficulty #)", None, false),
    r("Reflection of Perverted Faith (Difficulty #)", None, false),
    r("Reflection of Kalandra (Difficulty #)", Some(false), false),
    r("Reflection of Experimentation (Difficulty #)", None, false),
    r("Reflection of the Sun (Difficulty #)", Some(false), false),
    r("Reflection of the Monolith (Difficulty #)", None, false),
    r("Reflection of the Nightmare (Difficulty #)", None, false),
    r("Reflection of Azurite (Difficulty #)", None, false),
    r("Reflection of Paradise (Difficulty #)", Some(false), false),
    r("Reflection of Angling (Difficulty #)", Some(false), false),
];

/// `applyRules`.
///
/// # Errors
///
/// Where APT's code would throw.
pub fn apply_rules(filters: &mut Vec<StatFilter>) -> Result<(), Thrown> {
    let mut i = 0;
    while i < filters.len() {
        let filter = &mut filters[i];
        if let Some(rule) = RULES.iter().find(|r| r.stat_ref == filter.stat_ref) {
            if rule.any_difficulty {
                filter.roll = None;
            }
            if let Some(disabled) = rule.disabled {
                filter.disabled = disabled;
            }
        } else {
            let difficulty = filter
                .roll
                .as_ref()
                .ok_or(Thrown("reflection without roll"))?
                .value;
            if difficulty < 8.0 {
                filters.remove(i);
                continue;
            }
            filter.hidden = Some("low_tier_reflection".to_owned());
        }
        i += 1;
    }
    Ok(())
}
