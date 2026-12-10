//! Port of `filters/pseudo/utils.ts`.

use crate::filters::types::{FilterTag, StatFilter};
use poe_data::{Stat, StatGroupResolver, StatOrGroup};
use poe_parser::modifiers::ModifierType;
use poe_parser::stat_translations::resolve_translation;
use poe_parser::{ItemCategory, Thrown};

/// `findAndResolveByRef` (without resolve hint: no caller passes one).
///
/// # Errors
///
/// `Unexpected stat shape` when the stat is missing or has no trade id for `mod_type`.
pub fn find_and_resolve_by_ref(
    name: &str,
    mod_type: ModifierType,
    item_category: Option<ItemCategory>,
) -> Result<Stat, Thrown> {
    let stat = match poe_data::stat_by_ref(name) {
        Some(StatOrGroup::Stat(stat)) => Some(*stat),
        Some(StatOrGroup::Group(group)) => match group.resolve {
            StatGroupResolver::Select { .. } | StatGroupResolver::TrivialMerge => {
                resolve_translation(group, "", mod_type, item_category, None)
            }
            _ => None,
        },
        None => None,
    };
    stat.filter(|s| s.trade.ids.contains_key(mod_type.as_str()))
        .ok_or(Thrown("Unexpected stat shape"))
}

/// `pseudoStatByRef(...)!`.
///
/// # Errors
///
/// When the stat is missing.
pub fn pseudo_stat(stat_ref: &str) -> Result<Stat, Thrown> {
    poe_data::pseudo_stat_by_ref(stat_ref).ok_or(Thrown("unknown pseudo stat"))
}

/// `statToNotFilter`.
#[must_use]
pub fn stat_to_not_filter(
    stat: &Stat,
    mod_type: ModifierType,
    negate_string: bool,
    disabled: bool,
) -> StatFilter {
    let matcher = stat
        .matchers
        .iter()
        .find(|m| m.negate == negate_string)
        .or_else(|| stat.matchers.first());
    let mut filter = StatFilter::new(
        stat.trade.ids.get(mod_type.as_str()).cloned(),
        stat.stat_ref.clone(),
        matcher.map(|m| m.string.clone()).unwrap_or_default(),
        FilterTag::Type(mod_type),
        disabled,
    );
    filter.not = true;
    filter
}

/// `metaNotFilter`.
#[must_use]
pub fn meta_not_filter(disabled: bool) -> StatFilter {
    StatFilter::new(
        Some(vec!["item.not_group".to_owned()]),
        "Not",
        "Not",
        FilterTag::FILTER_GROUP,
        disabled,
    )
}

/// `metaCountOneFilter`.
#[must_use]
pub fn meta_count_one_filter(disabled: bool) -> StatFilter {
    StatFilter::new(
        Some(vec!["item.count_one_group".to_owned()]),
        "Count (1)",
        "Count (1)",
        FilterTag::FILTER_GROUP,
        disabled,
    )
}
