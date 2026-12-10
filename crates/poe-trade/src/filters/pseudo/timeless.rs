//! Port of `filters/pseudo/timeless-jewel.ts`.

use super::utils::{find_and_resolve_by_ref, meta_count_one_filter};
use crate::filters::stat_filters::{Ctx, calculated_stat_to_filter};
use crate::filters::types::{FilterGroup, FilterTag, GroupKind};
use poe_data::StatBetter;
use poe_parser::Thrown;
use poe_parser::modifiers::{ParsedModifier, sum_stats_by_mod_type};
use poe_parser::stat_translations::ParsedStat;

/// `filterTimelessJewelKeystones`.
///
/// # Errors
///
/// Where APT's code would throw.
pub fn filter_timeless_jewel_keystones(ctx: &mut Ctx<'_>) -> Result<(), Thrown> {
    let Some(seed_idx) = ctx
        .stats_by_type
        .iter()
        .position(|c| c.stat.better == StatBetter::NotComparable && c.stat.mod_family.is_some())
    else {
        return Ok(());
    };
    let seed = ctx.stats_by_type[seed_idx].clone();
    let first = seed
        .sources
        .first()
        .ok_or(Thrown("seed stat without source"))?;

    let mut group = FilterGroup {
        group: GroupKind::One,
        expanded: true,
        meta: meta_count_one_filter(false),
        stats: Vec::new(),
    };
    for family_ref in seed.stat.mod_family.iter().flatten() {
        let same = *family_ref == seed.stat.stat_ref;
        let calc = if same {
            seed.clone()
        } else {
            let family_stat =
                find_and_resolve_by_ref(family_ref, seed.mod_type, ctx.item.category)?;
            let translation = family_stat
                .matchers
                .first()
                .cloned()
                .ok_or(Thrown("stat without matcher"))?;
            sum_stats_by_mod_type(&[ParsedModifier {
                info: first.modifier.info.clone(),
                stats: vec![ParsedStat {
                    stat: family_stat,
                    translation,
                    roll: first.stat.roll,
                }],
            }])
            .into_iter()
            .next()
            .ok_or(Thrown("no summed stat"))?
        };
        let mut filter = calculated_stat_to_filter(&calc, ctx.search_in_range, ctx.item)?;
        if !same {
            filter.tag = FilterTag::PSEUDO;
            filter.disabled = true;
        }
        group.stats.push(filter);
    }
    ctx.stats_by_type.remove(seed_idx);
    ctx.groups.push(group);
    Ok(())
}
