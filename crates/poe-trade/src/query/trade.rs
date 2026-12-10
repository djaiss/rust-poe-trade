//! Item search request, port of `createTradeRequest` in
//! `renderer/src/web/price-check/trade/pathofexile-trade.ts`.

use super::json::{num, set_property};
use crate::categories::category_trade_id;
use crate::filters::pseudo::mercenary::{SEARCH_MODE_REQUIRED, decode_family_from_source};
use crate::filters::{
    FilterOrGroup, FilterRoll, FilterTag, FilterTagExtra, GroupKind, INTERNAL_TRADE_IDS,
    ItemFilters, MapBlighted, SearchFilter, StatFilter,
};
use poe_data::{Stat, StatOrGroup};
use poe_parser::modifiers::ModifierType;
use poe_parser::{ItemInfluence, Thrown};
use serde_json::{Map, Value, json};

const CRAFTED_MODIFIERS: [&str; 3] = [
    "# Crafted Modifiers",
    "# Crafted Prefix Modifiers",
    "# Crafted Suffix Modifiers",
];
const EMPTY_MODIFIERS: [&str; 3] = [
    "# Empty Modifiers",
    "# Empty Prefix Modifiers",
    "# Empty Suffix Modifiers",
];
const TOTAL_MODIFIERS: [&str; 3] = ["# Modifiers", "# Prefix Modifiers", "# Suffix Modifiers"];

fn influence_pseudo_text(influence: ItemInfluence) -> &'static str {
    match influence {
        ItemInfluence::Shaper => "Has Shaper Influence",
        ItemInfluence::Crusader => "Has Crusader Influence",
        ItemInfluence::Hunter => "Has Hunter Influence",
        ItemInfluence::Elder => "Has Elder Influence",
        ItemInfluence::Redeemer => "Has Redeemer Influence",
        ItemInfluence::Warlord => "Has Warlord Influence",
    }
}

/// `SearchMode.Optional`.
const SEARCH_MODE_OPTIONAL: f64 = 0.0;

/// `BareStatFilter` (+ `not`): what the query needs from a stat filter.
#[derive(Debug, Clone)]
struct Bare {
    trade_id: Vec<String>,
    roll: Option<FilterRoll>,
    option: Option<f64>,
    disabled: bool,
    not: bool,
}

/// `stat.tradeId`, which throws in APT when `undefined`.
fn ids(stat: &StatFilter) -> Result<&[String], Thrown> {
    stat.trade_id
        .as_deref()
        .ok_or(Thrown("filter without trade id"))
}

/// `stat.tradeId[0]` (`undefined` when the list is empty).
fn first_id(stat: &StatFilter) -> Result<Option<&str>, Thrown> {
    Ok(ids(stat)?.first().map(String::as_str))
}

fn is_internal(id: Option<&str>) -> bool {
    id.is_some_and(|id| INTERNAL_TRADE_IDS.contains(&id))
}

fn bare(stat: &StatFilter) -> Result<Bare, Thrown> {
    Ok(Bare {
        trade_id: ids(stat)?.to_vec(),
        roll: stat.roll.clone(),
        option: stat.option.map(|o| o.value),
        disabled: stat.disabled,
        not: stat.not,
    })
}

fn pseudo_id(stat_ref: &str) -> Result<Vec<String>, Thrown> {
    poe_data::pseudo_stat_by_ref(stat_ref)
        .and_then(|s| s.trade.ids.get(ModifierType::Pseudo.as_str()).cloned())
        .ok_or(Thrown("unknown pseudo stat"))
}

fn name_to_query(name: &str, discriminator: Option<&str>) -> Value {
    match discriminator.filter(|d| !d.is_empty()) {
        None => Value::String(name.to_owned()),
        Some(d) => json!({ "discriminator": d, "option": name }),
    }
}

fn non_empty(s: Option<&String>) -> Option<&str> {
    s.map(String::as_str).filter(|s| !s.is_empty())
}

fn truthy(v: Option<f64>) -> Option<f64> {
    v.filter(|v| poe_parser::js::truthy(*v))
}

/// `getMinMax`.
fn get_min_max(roll: Option<&FilterRoll>, divisor: f64) -> (Option<f64>, Option<f64>) {
    let Some(roll) = roll else {
        return (None, None);
    };
    let invert = roll.trade_invert.unwrap_or(false);
    let sign = if invert { -1.0 } else { 1.0 };
    let a = roll.min.map(|v| v * sign / divisor);
    let b = roll.max.map(|v| v * sign / divisor);
    if invert { (b, a) } else { (a, b) }
}

/// `tradeIdToQuery`.
fn trade_id_to_query(id: &str, stat: &Bare) -> Value {
    let mut roll = stat.roll.as_ref();
    let div = if id.starts_with("{div_by_100}") {
        100.0
    } else {
        1.0
    };
    #[allow(clippy::float_cmp, reason = "APT compares the roll exactly")]
    if id.starts_with("{empty}")
        || (id.starts_with("{empty_if_100}") && roll.is_some_and(|r| r.value == 100.0))
    {
        roll = None;
    }
    let id = if id.starts_with('{') {
        id.find('}').map_or(id, |i| &id[i + 1..])
    } else {
        id
    };
    let (min, max) = get_min_max(roll, div);
    let mut value = Map::new();
    if let Some(min) = min {
        value.insert("min".to_owned(), num(min));
    }
    if let Some(max) = max {
        value.insert("max".to_owned(), num(max));
    }
    if let Some(option) = stat.option {
        value.insert("option".to_owned(), num(option));
    }
    json!({ "id": id, "value": value, "disabled": stat.disabled })
}

fn every_trade_id_to_query(stat: &Bare) -> Vec<Value> {
    stat.trade_id
        .iter()
        .map(|id| trade_id_to_query(id, stat))
        .collect()
}

/// `appendAndFilter`: `groups[0]` is the default `and` group.
fn append_and_filter(stat: &Bare, groups: &mut Vec<Value>) {
    if stat.trade_id.len() == 1 {
        let filter = trade_id_to_query(&stat.trade_id[0], stat);
        push_filter(&mut groups[0], filter);
    } else {
        groups.push(json!({
            "type": "count",
            "value": { "min": 1 },
            "disabled": stat.disabled,
            "filters": every_trade_id_to_query(stat),
        }));
    }
}

fn push_filter(group: &mut Value, filter: Value) {
    if let Some(Value::Array(filters)) = group.get_mut("filters") {
        filters.push(filter);
    }
}

/// `weightedGroupToQuery`: `(value, filters)`.
fn weighted_group_to_query(
    all_of: &[Vec<String>],
    some_of_min: usize,
    some_of: &[Vec<String>],
) -> (Value, Vec<Value>) {
    // max possible surplus from `someOf` ids
    let surplus = some_of.len().saturating_sub(some_of_min);
    // the weight for all `allOf` conditions must overpower the `someOf` surplus
    let weight = surplus + 1;
    let total_min = some_of_min + all_of.len() * weight;
    let mut flat_ids: Vec<&str> = Vec::new();
    for family in all_of {
        for id in family {
            flat_ids.extend(std::iter::repeat_n(id.as_str(), weight));
        }
    }
    flat_ids.extend(some_of.iter().flatten().map(String::as_str));
    (
        json!({ "min": total_min }),
        flat_ids.into_iter().map(|id| json!({ "id": id })).collect(),
    )
}

fn weighted_group(all_of: &[Vec<String>], some_of_min: usize, some_of: &[Vec<String>]) -> Value {
    let (value, filters) = weighted_group_to_query(all_of, some_of_min, some_of);
    json!({ "type": "mercenary", "disabled": false, "value": value, "filters": filters })
}

/// `createTradeRequest`: the body of `POST /api/trade/search/{league}`.
///
/// # Errors
///
/// Where APT's code would throw.
#[allow(
    clippy::too_many_lines,
    reason = "straight port of APT's createTradeRequest"
)]
pub fn create_trade_request(
    filters: &ItemFilters,
    stats: &[FilterOrGroup],
) -> Result<Value, Thrown> {
    let trade = &filters.trade;
    let listing_status = if trade.offline {
        "any"
    } else if trade.merchant_only {
        "securable"
    } else {
        "available"
    };
    let mut groups: Vec<Value> = vec![json!({ "type": "and", "filters": [] })];
    let mut qf = Map::new();
    let mut name: Option<Value> = None;
    let mut item_type: Option<Value> = None;

    if let Some(currency) = non_empty(trade.currency.as_ref()) {
        set_property(
            &mut qf,
            "trade_filters.filters.price.option",
            Some(json!(currency)),
        );
    }
    if trade.collapse_listings == crate::filters::CollapseListings::Api
        && (trade.offline || !trade.merchant_only || trade.collapse_merchant)
    {
        set_property(
            &mut qf,
            "trade_filters.filters.collapse.option",
            Some(json!("true")),
        );
    }
    if let Some(listed) = non_empty(trade.listed.as_ref()) {
        set_property(
            &mut qf,
            "trade_filters.filters.indexed.option",
            Some(json!(listed)),
        );
    }

    let mut active: &SearchFilter = match &filters.search_relaxed {
        Some(relaxed) if relaxed.disabled != Some(true) => relaxed,
        _ => &filters.search_exact,
    };
    if let Some(sub) = &active.sub
        && sub.disabled != Some(true)
    {
        active = sub;
    }
    let disc = non_empty(active.discriminator_trade.as_ref());
    if let Some(n) = non_empty(active.name_trade.as_ref()).or(non_empty(active.name.as_ref())) {
        name = Some(name_to_query(n, disc));
    }
    if let Some(t) =
        non_empty(active.base_type_trade.as_ref()).or(non_empty(active.base_type.as_ref()))
    {
        item_type = Some(name_to_query(t, disc));
    }

    if filters.foil.as_ref().is_some_and(|f| !f.disabled) {
        set_property(
            &mut qf,
            "type_filters.filters.rarity.option",
            Some(json!("uniquefoil")),
        );
    } else if let Some(rarity) = &filters.rarity {
        let value = if rarity.disabled {
            "nonunique"
        } else {
            rarity.value
        };
        set_property(
            &mut qf,
            "type_filters.filters.rarity.option",
            Some(json!(value)),
        );
    }

    if let Some(category) = active.category {
        let id = category_trade_id(category).ok_or(Thrown("Invalid category"))?;
        set_property(
            &mut qf,
            "type_filters.filters.category.option",
            Some(json!(id)),
        );
    }

    let s_bool = |b: bool| Some(json!(if b { "true" } else { "false" }));
    if let Some(c) = &filters.corrupted {
        if !c.value || c.exact == Some(true) {
            set_property(
                &mut qf,
                "misc_filters.filters.corrupted.option",
                s_bool(c.value),
            );
        }
        if c.value && !c.twice {
            set_property(
                &mut qf,
                "misc_filters.filters.twice_corrupted.option",
                s_bool(c.twice),
            );
        }
    }
    if filters.fractured.as_ref().is_some_and(|f| !f.value) {
        set_property(
            &mut qf,
            "misc_filters.filters.fractured_item.option",
            s_bool(false),
        );
    }
    if filters.imbued_gem.as_ref().is_some_and(|f| f.disabled) {
        set_property(
            &mut qf,
            "misc_filters.filters.gem_imbued.option",
            s_bool(false),
        );
    }
    if filters.split.as_ref().is_some_and(|f| f.disabled) {
        set_property(&mut qf, "misc_filters.filters.split.option", s_bool(false));
    }
    if filters.foulborn.as_ref().is_some_and(|f| !f.value) {
        set_property(
            &mut qf,
            "misc_filters.filters.foulborn_item.option",
            s_bool(false),
        );
    }
    if filters.vestigial.as_ref().is_some_and(|f| !f.value) {
        set_property(
            &mut qf,
            "misc_filters.filters.vestigial.option",
            s_bool(false),
        );
    }
    if filters.mirrored.as_ref().is_some_and(|f| f.disabled) {
        set_property(
            &mut qf,
            "misc_filters.filters.mirrored.option",
            s_bool(false),
        );
    }
    if filters.not_catalysed.as_ref().is_some_and(|f| !f.disabled) {
        set_property(&mut qf, "misc_filters.filters.quality.max", Some(num(0.0)));
    }

    let enabled =
        |f: &Option<crate::filters::FilterNumeric>| f.as_ref().filter(|f| !f.disabled).cloned();
    if let Some(f) = enabled(&filters.gem_level) {
        set_property(
            &mut qf,
            "misc_filters.filters.gem_level.min",
            Some(num(f.value)),
        );
    }
    if let Some(f) = enabled(&filters.quality) {
        set_property(
            &mut qf,
            "misc_filters.filters.quality.min",
            Some(num(f.value)),
        );
    }
    if let Some(f) = enabled(&filters.item_level) {
        set_property(&mut qf, "misc_filters.filters.ilvl.min", Some(num(f.value)));
        if let Some(max) = truthy(f.max) {
            set_property(&mut qf, "misc_filters.filters.ilvl.max", Some(num(max)));
        }
    }
    if let Some(f) = enabled(&filters.stack_size) {
        set_property(
            &mut qf,
            "misc_filters.filters.stack_size.min",
            Some(num(f.value)),
        );
    }
    if let Some(f) = enabled(&filters.linked_sockets) {
        set_property(
            &mut qf,
            "socket_filters.filters.links.min",
            Some(num(f.value)),
        );
    }
    if let Some(f) = enabled(&filters.white_sockets) {
        set_property(
            &mut qf,
            "socket_filters.filters.sockets.w",
            Some(num(f.value)),
        );
    }
    if let Some(f) = enabled(&filters.map_tier) {
        set_property(
            &mut qf,
            "map_filters.filters.map_tier.min",
            Some(num(f.value)),
        );
        set_property(
            &mut qf,
            "map_filters.filters.map_tier.max",
            Some(num(f.value)),
        );
    }
    if let Some(blighted) = &filters.map_blighted {
        match blighted.value {
            MapBlighted::Kind("Blighted") => {
                set_property(
                    &mut qf,
                    "map_filters.filters.map_blighted.option",
                    s_bool(true),
                );
            }
            MapBlighted::Kind("Blight-ravaged") => {
                set_property(
                    &mut qf,
                    "map_filters.filters.map_uberblighted.option",
                    s_bool(true),
                );
            }
            MapBlighted::No(false) => {
                set_property(
                    &mut qf,
                    "map_filters.filters.map_blighted.option",
                    s_bool(false),
                );
                set_property(
                    &mut qf,
                    "map_filters.filters.map_uberblighted.option",
                    s_bool(false),
                );
            }
            _ => {}
        }
    }
    if let Some(reward) = &filters.map_completion_reward {
        set_property(
            &mut qf,
            "map_filters.filters.map_completion_reward.option",
            Some(json!(reward.name_trade)),
        );
    }
    if filters.unidentified.as_ref().is_some_and(|f| !f.disabled) {
        set_property(
            &mut qf,
            "misc_filters.filters.identified.option",
            s_bool(false),
        );
    }
    if let Some(f) = enabled(&filters.area_level) {
        set_property(
            &mut qf,
            "map_filters.filters.area_level.min",
            Some(num(f.value)),
        );
        if let Some(max) = truthy(f.max) {
            set_property(
                &mut qf,
                "map_filters.filters.area_level.max",
                Some(num(max)),
            );
        }
    }
    if let Some(f) = enabled(&filters.sentinel_charge) {
        set_property(
            &mut qf,
            "sentinel_filters.filters.sentinel_durability.min",
            Some(num(f.value)),
        );
    }

    for stat in stats {
        let FilterOrGroup::Filter(stat) = stat else {
            continue;
        };
        let Some(id) = first_id(stat)? else {
            return Err(Thrown("filter without trade id"));
        };
        if !id.starts_with("item.") {
            continue;
        }

        if id == "item.has_empty_modifier" {
            let option = stat
                .option
                .ok_or(Thrown("empty modifier without option"))?
                .value;
            #[allow(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "0, 1 or 2"
            )]
            let idx = option as usize;
            let first = |refs: &[&str; 3], i: usize| -> Result<String, Thrown> {
                let r = refs.get(i).ok_or(Thrown("bad empty modifier option"))?;
                pseudo_id(r)?
                    .into_iter()
                    .next()
                    .ok_or(Thrown("pseudo stat without id"))
            };
            let crafted = first(&CRAFTED_MODIFIERS, idx)?;
            let empty = first(&EMPTY_MODIFIERS, idx)?;
            let total = first(&TOTAL_MODIFIERS, 0)?;
            for (other, min) in [(crafted, 1), (total, 6)] {
                groups.push(json!({
                    "type": "count",
                    "value": { "min": 1, "max": 1 },
                    "disabled": stat.disabled,
                    "filters": [
                        { "id": empty, "value": { "min": 1, "max": 1 }, "disabled": stat.disabled },
                        { "id": other, "value": { "min": min }, "disabled": stat.disabled },
                    ],
                }));
            }
        }

        if stat.disabled {
            continue;
        }

        let input = stat.roll.as_ref();
        let min = || input.and_then(|r| r.min).map(num);
        let max = || input.and_then(|r| r.max).map(num);
        let path = match id {
            "item.base_percentile" => Some("armour_filters.filters.base_defence_percentile"),
            "item.memory_strands" => Some("misc_filters.filters.memory_level"),
            "item.armour" => Some("armour_filters.filters.ar"),
            "item.evasion_rating" => Some("armour_filters.filters.ev"),
            "item.energy_shield" => Some("armour_filters.filters.es"),
            "item.ward" => Some("armour_filters.filters.ward"),
            "item.block" => Some("armour_filters.filters.block"),
            "item.total_dps" => Some("weapon_filters.filters.dps"),
            "item.physical_dps" => Some("weapon_filters.filters.pdps"),
            "item.elemental_dps" => Some("weapon_filters.filters.edps"),
            "item.crit" => Some("weapon_filters.filters.crit"),
            "item.aps" => Some("weapon_filters.filters.aps"),
            "item.map_item_quantity" => Some("map_filters.filters.map_iiq"),
            "item.map_atlas_drops" => Some("map_filters.filters.map_bonus"),
            "item.map_item_rarity" => Some("map_filters.filters.map_iir"),
            "item.map_pack_size" => Some("map_filters.filters.map_packsize"),
            "item.heist_wings_revealed" => Some("heist_filters.filters.heist_wings"),
            "item.heist_wings_total" => Some("heist_filters.filters.heist_max_wings"),
            "item.chart_sulphur" => Some("map_filters.filters.chart_sulphur"),
            _ => None,
        };
        let heist_job = match id {
            "item.heist_job_agility" => Some("heist_filters.filters.heist_agility"),
            "item.heist_job_bruteforce" => Some("heist_filters.filters.heist_brute_force"),
            "item.heist_job_counterthaumaturgy" => {
                Some("heist_filters.filters.heist_counter_thaumaturgy")
            }
            "item.heist_job_deception" => Some("heist_filters.filters.heist_deception"),
            "item.heist_job_demolition" => Some("heist_filters.filters.heist_demolition"),
            "item.heist_job_engineering" => Some("heist_filters.filters.heist_engineering"),
            "item.heist_job_lockpicking" => Some("heist_filters.filters.heist_lockpicking"),
            "item.heist_job_perception" => Some("heist_filters.filters.heist_perception"),
            "item.heist_job_trapdisarmament" => {
                Some("heist_filters.filters.heist_trap_disarmament")
            }
            _ => None,
        };
        if let Some(path) = path {
            input.ok_or(Thrown("property filter without roll"))?;
            set_property(&mut qf, &format!("{path}.min"), min());
            set_property(&mut qf, &format!("{path}.max"), max());
        } else if let Some(path) = heist_job {
            input.ok_or(Thrown("property filter without roll"))?;
            set_property(
                &mut qf,
                &format!("{path}.min"),
                Some(min().unwrap_or_else(|| num(1.0))),
            );
            set_property(&mut qf, &format!("{path}.max"), max());
        } else if id == "item.heist_target_priceless" {
            set_property(
                &mut qf,
                "heist_filters.filters.heist_objective_value.option",
                Some(json!("priceless")),
            );
        } else if id == "item.stored_experience" {
            let roll = input.ok_or(Thrown("property filter without roll"))?;
            set_property(
                &mut qf,
                "misc_filters.filters.stored_experience.min",
                roll.min.map(|v| num(v * 1_000_000.0)),
            );
            set_property(
                &mut qf,
                "misc_filters.filters.stored_experience.max",
                roll.max.map(|v| num(v * 1_000_000.0)),
            );
        }
    }

    // Mercenary primary skills are always searched
    let stats: Vec<FilterOrGroup> = stats
        .iter()
        .map(|s| match s {
            FilterOrGroup::Filter(f)
                if f.tag == FilterTag::Extra(FilterTagExtra::MercenaryPrimary) =>
            {
                FilterOrGroup::Filter(StatFilter {
                    disabled: false,
                    ..f.clone()
                })
            }
            other => other.clone(),
        })
        .collect();

    let mut real_stats: Vec<Bare> = Vec::new();
    for stat in &stats {
        if let FilterOrGroup::Filter(f) = stat
            && !is_internal(first_id(f)?)
        {
            real_stats.push(bare(f)?);
        }
    }
    if let Some(veiled) = &filters.veiled {
        for stat_ref in &veiled.stat_refs {
            let db_stats: Vec<Stat> =
                match poe_data::stat_by_ref(stat_ref).ok_or(Thrown("unknown veiled stat"))? {
                    StatOrGroup::Group(g) => g.stats,
                    StatOrGroup::Stat(s) => vec![*s],
                };
            real_stats.push(Bare {
                trade_id: db_stats
                    .iter()
                    .filter_map(|s| s.trade.ids.get(ModifierType::Veiled.as_str()))
                    .filter_map(|ids| ids.first().cloned())
                    .collect(),
                roll: None,
                option: None,
                disabled: veiled.disabled,
                not: false,
            });
        }
    }
    if let Some(influences) = &filters.influences {
        for influence in influences {
            real_stats.push(Bare {
                trade_id: pseudo_id(influence_pseudo_text(influence.value))?,
                roll: None,
                option: None,
                disabled: influence.disabled,
                not: false,
            });
        }
    }

    let mut q_not: Vec<Value> = Vec::new();

    for group in &stats {
        let FilterOrGroup::Group(group) = group else {
            continue;
        };
        match group.group {
            GroupKind::Not => {
                let mut filters = Vec::new();
                for s in &group.stats {
                    filters.extend(every_trade_id_to_query(&bare(s)?));
                }
                groups.push(
                    json!({ "type": "not", "disabled": group.meta.disabled, "filters": filters }),
                );
            }
            GroupKind::One => {
                let mut filters = Vec::new();
                for s in &group.stats {
                    filters.extend(every_trade_id_to_query(&bare(s)?));
                }
                groups.push(json!({
                    "type": "count",
                    "value": { "min": 1 },
                    "disabled": group.meta.disabled || group.stats.iter().all(|s| s.disabled),
                    "filters": filters,
                }));
            }
            GroupKind::Mercenary => {
                mercenary_group(group, &mut groups, &mut q_not)?;
            }
        }
    }

    for stat in &real_stats {
        if stat.not {
            q_not.extend(every_trade_id_to_query(stat));
        } else {
            append_and_filter(stat, &mut groups);
        }
    }
    if !q_not.is_empty() {
        groups.push(json!({ "type": "not", "filters": q_not }));
    }

    let mut query = Map::new();
    query.insert("status".to_owned(), json!({ "option": listing_status }));
    if let Some(name) = name {
        query.insert("name".to_owned(), name);
    }
    if let Some(item_type) = item_type {
        query.insert("type".to_owned(), item_type);
    }
    query.insert("stats".to_owned(), Value::Array(groups));
    query.insert("filters".to_owned(), Value::Object(qf));
    Ok(json!({ "query": query, "sort": { "price": "asc" } }))
}

#[allow(
    clippy::too_many_lines,
    reason = "straight port of APT's mercenary branch"
)]
fn mercenary_group(
    group: &crate::filters::FilterGroup,
    groups: &mut Vec<Value>,
    q_not: &mut Vec<Value>,
) -> Result<(), Thrown> {
    let skill = &group.meta;
    let stats = &group.stats;

    if skill.tag == FilterTag::Extra(FilterTagExtra::MercenaryPrimary) {
        append_and_filter(
            &Bare {
                disabled: false,
                ..bare(skill)?
            },
            groups,
        );
    } else if !skill.disabled {
        append_and_filter(&bare(skill)?, groups);
    }

    let mut socketed = Vec::new();
    for s in stats {
        if !s.not && !is_internal(first_id(s)?) {
            socketed.push(s);
        }
    }
    let option = |s: &StatFilter| {
        s.option
            .map(|o| o.value)
            .ok_or(Thrown("support without option"))
    };
    let mut optional = Vec::new();
    let mut required = Vec::new();
    for s in &socketed {
        if s.disabled {
            continue;
        }
        #[allow(clippy::float_cmp, reason = "search modes are 0 or 1")]
        let mode = option(s)?;
        #[allow(clippy::float_cmp, reason = "search modes are 0 or 1")]
        if mode == SEARCH_MODE_OPTIONAL {
            optional.push(*s);
        } else if mode == SEARCH_MODE_REQUIRED {
            required.push(*s);
        }
    }

    let mut local_not_mode = false;
    for s in stats {
        if first_id(s)? == Some("item.mercenary_6link") {
            local_not_mode = true;
        }
    }
    let local_not: Vec<&StatFilter> = if local_not_mode {
        stats.iter().filter(|s| s.not && !s.disabled).collect()
    } else {
        Vec::new()
    };
    let skill_ids = ids(skill)?.to_vec();
    let count_max_tier = |list: &[&StatFilter]| -> i64 {
        let n = list
            .iter()
            .filter(|s| {
                s.mercenary
                    .as_ref()
                    .and_then(|m| m.max_tier)
                    .unwrap_or(false)
            })
            .count();
        i64::try_from(n).unwrap_or(i64::MAX)
    };

    for stat in stats {
        if skill.disabled || required.len() == 5 {
            break;
        }
        if stat.not {
            if local_not_mode {
                continue;
            }
            // add only when enabled, so we don't clutter web UI when players
            // want to open in a browser and check the filters applied
            if !stat.disabled {
                q_not.extend(every_trade_id_to_query(&bare(stat)?));
            }
        } else if first_id(stat)? == Some("item.mercenary_6link") {
            let force_enabled = stat.disabled && !local_not.is_empty();
            if stat.disabled && !force_enabled {
                continue;
            }
            let possible: Vec<Vec<&Stat>> = stat
                .sources
                .iter()
                .map(decode_family_from_source)
                .filter(|family| {
                    !local_not.iter().any(|n| {
                        let head = family[0];
                        let canonical = head
                            .mercenary
                            .as_ref()
                            .and_then(|m| m.get("canonical"))
                            .and_then(Value::as_str);
                        Some(n.stat_ref.as_str()) == canonical || n.stat_ref == head.stat_ref
                    })
                })
                .collect();
            let mut tier3 = stat.roll.as_ref().and_then(|r| r.min).map_or(0.0, |m| {
                poe_parser::js::min(poe_parser::js::max(m, 0.0), 5.0)
            });

            let opt_max = if optional.len() >= 2 {
                count_max_tier(&optional) - 1
            } else {
                0
            };
            let max_tier_enabled = count_max_tier(&required) + opt_max;
            #[allow(clippy::cast_precision_loss, reason = "at most a few gems")]
            if force_enabled || max_tier_enabled as f64 >= tier3 {
                tier3 = 0.0;
            }
            let pseudo = |s: &Stat| {
                s.trade
                    .ids
                    .get(ModifierType::Pseudo.as_str())
                    .cloned()
                    .unwrap_or_default()
            };
            if tier3 < 5.0 {
                // 6-Link group
                let some_of: Vec<Vec<String>> = possible
                    .iter()
                    .map(|family| {
                        let mut family: Vec<&Stat> = family.clone();
                        if family.len() >= 3 {
                            let synthetic = family[0]
                                .mercenary
                                .as_ref()
                                .and_then(|m| m.get("syntheticFamily"))
                                .is_some_and(|v| !v.is_null() && v != &Value::Bool(false));
                            let min_tier = if synthetic { 3.0 } else { 2.0 };
                            family.retain(|s| {
                                s.mercenary
                                    .as_ref()
                                    .and_then(|m| m.get("tier"))
                                    .and_then(Value::as_f64)
                                    .is_some_and(|t| t >= min_tier)
                            });
                        }
                        family.iter().flat_map(|s| pseudo(s)).collect()
                    })
                    .collect();
                groups.push(weighted_group(
                    std::slice::from_ref(&skill_ids),
                    5,
                    &some_of,
                ));
            }
            if tier3 > 0.0 {
                // Tier-3 Gems group: any last gem of a family counts as Tier 3
                let some_of: Vec<Vec<String>> = possible
                    .iter()
                    .map(|family| family.last().map(|s| pseudo(s)).unwrap_or_default())
                    .collect();
                #[allow(
                    clippy::cast_possible_truncation,
                    clippy::cast_sign_loss,
                    reason = "0 to 5"
                )]
                let min = tier3 as usize;
                groups.push(weighted_group(
                    std::slice::from_ref(&skill_ids),
                    min,
                    &some_of,
                ));
            }
        }
    }

    if optional.len() >= 2 {
        // Mixed N-1 & AND group
        let mut all_of = vec![skill_ids.clone()];
        for s in &required {
            all_of.push(ids(s)?.to_vec());
        }
        let some_of = optional
            .iter()
            .map(|s| ids(s).map(<[String]>::to_vec))
            .collect::<Result<Vec<_>, _>>()?;
        groups.push(weighted_group(&all_of, optional.len() - 1, &some_of));
    } else {
        // AND group. Not using `weightedGroupToQuery` for better trade site experience
        let mut filters = every_trade_id_to_query(&bare(skill)?);
        for s in &socketed {
            let optional_mode = option(s)?;
            #[allow(clippy::float_cmp, reason = "search modes are 0 or 1")]
            let disabled = if optional_mode == SEARCH_MODE_OPTIONAL {
                true
            } else {
                s.disabled
            };
            filters.extend(every_trade_id_to_query(&Bare {
                option: None,
                disabled,
                ..bare(s)?
            }));
        }
        let mut g = json!({
            "type": "mercenary",
            "disabled": skill.disabled || required.is_empty(),
            "filters": filters,
        });
        if !skill.disabled && !required.is_empty() {
            g["value"] = json!({ "min": 1 + required.len() });
        }
        groups.push(g);
    }
    Ok(())
}
