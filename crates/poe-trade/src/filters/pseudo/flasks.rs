//! Port of `filters/pseudo/flasks.ts`.

use super::utils::{find_and_resolve_by_ref, stat_to_not_filter};
use crate::filters::stat_filters::Ctx;
use poe_parser::modifiers::ModifierType;
use poe_parser::{ItemRarity, Thrown};

const INCR_CHARGE_RECOVERY: &str = "#% increased Charge Recovery";
const INCR_EFFECT: &str = "#% increased effect";

/// `applyFlaskHybridMod` (<https://github.com/SnosMe/awakened-poe-trade/issues/758>).
///
/// # Errors
///
/// Where APT's code would throw.
pub fn apply_flask_hybrid_mod(ctx: &mut Ctx<'_>) -> Result<(), Thrown> {
    let applicable = ctx.item.rarity == Some(ItemRarity::Magic)
        && ctx
            .filters
            .iter()
            .any(|f| f.stat_ref == INCR_CHARGE_RECOVERY)
        && !ctx.filters.iter().any(|f| f.stat_ref == INCR_EFFECT);
    if !applicable {
        return Ok(());
    }
    let stat = find_and_resolve_by_ref(INCR_EFFECT, ModifierType::Explicit, ctx.item.category)?;
    let filter = stat_to_not_filter(&stat, ModifierType::Explicit, true, false);
    let insert_after = ctx
        .filters
        .iter()
        .position(|f| f.stat_ref == INCR_CHARGE_RECOVERY)
        .map_or(0, |i| i + 1);
    ctx.filters.insert(insert_after, filter);
    Ok(())
}
