//! Port of `filters/pseudo/maps.ts`.

use super::item_property::{
    MAX_SAFE_INTEGER, NoSourcePseudo, Prop, no_source_pseudo_to_filter, prop_to_filter,
};
use super::utils::{find_and_resolve_by_ref, pseudo_stat, stat_to_not_filter};
use crate::filters::stat_filters::Ctx;
use poe_parser::modifiers::{ModifierType, StatRoll};
use poe_parser::{ItemCategory as C, ItemRarity, Thrown, js};

const MORE_THREADS: &str = "More Scarabs: #%";
const MORE_MAPS: &str = "More Maps: #%";
const MORE_DIVINATION_CARDS: &str = "More Divination Cards: #%";
const MORE_CURRENCY: &str = "More Currency: #%";
const EXPLICIT_MODIFIERS: &str = "# Modifiers";

const VALDO_LETHAL_STATS: &[&str] = &["Players who Die in area are sent to the Void"];

fn truthy(v: Option<f64>) -> Option<f64> {
    v.filter(|v| js::truthy(*v))
}

fn open_roll(value: f64) -> StatRoll {
    StatRoll {
        value,
        min: 0.0,
        max: MAX_SAFE_INTEGER,
    }
}

struct AreaDisabled {
    item_quantity: bool,
    item_rarity: bool,
    pack_size: bool,
}

fn area_props(disabled: &AreaDisabled, ctx: &mut Ctx<'_>) -> Result<(), Thrown> {
    let item = ctx.item;
    let props = [
        (
            item.area_item_quantity,
            "Item Quantity: +#%",
            "item.map_item_quantity",
            disabled.item_quantity,
        ),
        // reuse quant
        (
            item.area_atlas_drops,
            "Atlas Drops: +#%",
            "item.map_atlas_drops",
            disabled.item_quantity,
        ),
        (
            item.area_item_rarity,
            "Item Rarity: +#%",
            "item.map_item_rarity",
            disabled.item_rarity,
        ),
        (
            item.area_pack_size,
            "Monster Pack Size: +#%",
            "item.map_pack_size",
            disabled.pack_size,
        ),
    ];
    for (value, stat_ref, trade_id, disabled) in props {
        if let Some(value) = truthy(value) {
            let filter = prop_to_filter(
                Prop {
                    disabled: Some(disabled),
                    ..Prop::new(stat_ref, trade_id, Some(open_roll(value)))
                },
                item,
                ctx.search_in_range,
            )?;
            ctx.filters.push(filter);
        }
    }
    Ok(())
}

fn push_pseudo(
    ctx: &mut Ctx<'_>,
    stat_ref: &str,
    roll: Option<StatRoll>,
    disabled: bool,
    search_in_range: f64,
) -> Result<(), Thrown> {
    let filter = no_source_pseudo_to_filter(
        NoSourcePseudo {
            pseudo: pseudo_stat(stat_ref)?,
            roll,
            dp: None,
            disabled: Some(disabled),
            hidden: None,
        },
        ctx.item,
        search_in_range,
    )?;
    ctx.filters.push(filter);
    Ok(())
}

/// `mapProps`.
///
/// # Errors
///
/// Where APT's code would throw.
pub fn map_props(bulk: bool, ctx: &mut Ctx<'_>) -> Result<(), Thrown> {
    let item = ctx.item;
    if item.category != Some(C::Map)
        || item.map_completion_reward.is_some()
        || item.rarity == Some(ItemRarity::Unique)
    {
        return Ok(());
    }
    let range = ctx.search_in_range;

    if !bulk {
        let has_valuable_drops = [
            item.map_more_threads,
            item.map_more_currency,
            item.map_more_div_cards,
        ]
        .into_iter()
        .any(|v| truthy(v).is_some());
        area_props(
            &AreaDisabled {
                item_quantity: false,
                item_rarity: has_valuable_drops,
                pack_size: false,
            },
            ctx,
        )?;
        let more = [
            (item.map_more_maps, MORE_MAPS, true),
            (item.map_more_threads, MORE_THREADS, false),
            (item.map_more_currency, MORE_CURRENCY, false),
            (item.map_more_div_cards, MORE_DIVINATION_CARDS, false),
        ];
        for (value, stat_ref, disabled) in more {
            if let Some(value) = truthy(value) {
                push_pseudo(ctx, stat_ref, Some(open_roll(value)), disabled, range)?;
            }
        }
    }

    let explicit_mods = item
        .new_mods
        .iter()
        .filter(|m| {
            matches!(
                m.info.mod_type,
                ModifierType::Explicit | ModifierType::Fractured
            )
        })
        .count();
    if explicit_mods >= 8 {
        let count = f64::from(u32::try_from(explicit_mods).unwrap_or(u32::MAX));
        let roll = Some(StatRoll {
            value: count,
            min: 0.0,
            max: 9.0,
        });
        push_pseudo(ctx, EXPLICIT_MODIFIERS, roll, false, 0.0)?;
    }
    Ok(())
}

/// `chartProps`.
///
/// # Errors
///
/// Where APT's code would throw.
pub fn chart_props(bulk: bool, ctx: &mut Ctx<'_>) -> Result<(), Thrown> {
    let item = ctx.item;
    if bulk || item.category != Some(C::Chart) {
        return Ok(());
    }
    area_props(
        &AreaDisabled {
            item_quantity: false,
            item_rarity: false,
            pack_size: false,
        },
        ctx,
    )?;
    if let Some(sulphur) = truthy(item.chart_sulphur) {
        let filter = prop_to_filter(
            Prop {
                disabled: Some(false),
                ..Prop::new(
                    "Dead Man's Sulphur: +#%",
                    "item.chart_sulphur",
                    Some(open_roll(sulphur)),
                )
            },
            item,
            ctx.search_in_range,
        )?;
        ctx.filters.push(filter);
    }
    Ok(())
}

/// `valdoBadMods`.
///
/// # Errors
///
/// Where APT's code would throw.
pub fn valdo_bad_mods(ctx: &mut Ctx<'_>) -> Result<(), Thrown> {
    if ctx.item.map_completion_reward.is_none() {
        return Ok(());
    }
    for lethal in VALDO_LETHAL_STATS {
        if ctx
            .item
            .stats_by_type
            .iter()
            .any(|c| c.stat.stat_ref == *lethal)
        {
            continue;
        }
        let stat = find_and_resolve_by_ref(lethal, ModifierType::Explicit, ctx.item.category)?;
        ctx.filters.push(stat_to_not_filter(
            &stat,
            ModifierType::Explicit,
            false,
            false,
        ));
    }
    Ok(())
}
