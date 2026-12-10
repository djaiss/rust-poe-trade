//! Port of `filters/pseudo/heist.ts`.

use super::item_property::{MAX_SAFE_INTEGER, Prop, prop_to_filter};
use super::utils::{pseudo_stat, stat_to_not_filter};
use crate::filters::stat_filters::Ctx;
use crate::filters::types::FilterTag;
use poe_parser::modifiers::{ModifierType, StatRoll};
use poe_parser::{ItemCategory as C, ItemRarity, Thrown, js};

const ENCHANT_MODS: &str = "# Enchant Modifiers";

/// `applyHeistRules`.
///
/// # Errors
///
/// Where APT's code would throw.
pub fn apply_heist_rules(ctx: &mut Ctx<'_>) -> Result<(), Thrown> {
    apply_contract_rules(ctx)?;
    apply_blueprint_rules(ctx)
}

fn open_roll(value: f64) -> StatRoll {
    StatRoll {
        value,
        min: 0.0,
        max: MAX_SAFE_INTEGER,
    }
}

fn apply_contract_rules(ctx: &mut Ctx<'_>) -> Result<(), Thrown> {
    let item = ctx.item;
    if item.category != Some(C::HeistContract) || item.rarity == Some(ItemRarity::Unique) {
        return Ok(());
    }
    let Some(contract) = &item.heist_contract else {
        return Ok(());
    };
    if let (Some(job), Some(level)) = (
        contract.required_job,
        contract.job_level.filter(|l| js::truthy(*l)),
    ) {
        let internal_id = match job {
            "Lockpicking" => "item.heist_job_lockpicking",
            "Brute Force" => "item.heist_job_bruteforce",
            "Perception" => "item.heist_job_perception",
            "Demolition" => "item.heist_job_demolition",
            "Counter-Thaumaturgy" => "item.heist_job_counterthaumaturgy",
            "Trap Disarmament" => "item.heist_job_trapdisarmament",
            "Agility" => "item.heist_job_agility",
            "Deception" => "item.heist_job_deception",
            _ => "item.heist_job_engineering",
        };
        let filter = prop_to_filter(
            Prop {
                disabled: Some(false),
                ..Prop::new(internal_id, internal_id, Some(open_roll(level)))
            },
            item,
            0.0,
        )?;
        ctx.filters.push(filter);
    }
    if contract.target_value == Some("Priceless") {
        let filter = prop_to_filter(
            Prop {
                disabled: Some(false),
                ..Prop::new(
                    "Heist Target: Priceless",
                    "item.heist_target_priceless",
                    None,
                )
            },
            item,
            ctx.search_in_range,
        )?;
        ctx.filters.push(filter);
    }
    Ok(())
}

fn apply_blueprint_rules(ctx: &mut Ctx<'_>) -> Result<(), Thrown> {
    let item = ctx.item;
    if item.category != Some(C::HeistBlueprint) || item.rarity == Some(ItemRarity::Unique) {
        return Ok(());
    }
    if !ctx.filters.iter().any(|f| f.tag == FilterTag::ENCHANT) {
        let stat = pseudo_stat(ENCHANT_MODS)?;
        ctx.filters.push(stat_to_not_filter(
            &stat,
            ModifierType::Pseudo,
            false,
            false,
        ));
    }
    let blueprint = item
        .heist_blueprint
        .as_ref()
        .ok_or(Thrown("blueprint without info"))?;
    for (stat_ref, trade_id, value) in [
        (
            "Wings Revealed: #",
            "item.heist_wings_revealed",
            blueprint.wings_revealed,
        ),
        (
            "Total Wings: #",
            "item.heist_wings_total",
            blueprint.wings_total,
        ),
    ] {
        let filter = prop_to_filter(
            Prop {
                disabled: Some(false),
                ..Prop::new(
                    stat_ref,
                    trade_id,
                    Some(open_roll(value.unwrap_or(f64::NAN))),
                )
            },
            item,
            0.0,
        )?;
        ctx.filters.push(filter);
    }
    Ok(())
}
