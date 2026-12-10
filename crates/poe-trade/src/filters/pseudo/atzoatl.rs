//! Port of `filters/pseudo/atzoatl-rules.ts` (Chronicle of Atzoatl).

use crate::filters::types::StatFilter;
use poe_parser::Thrown;

const HIDDEN_GREEDY: &str = "filters.hide_greedy";

/// `IncursionRoom`.
const OPEN: f64 = 1.0;
const OBSTRUCTED: f64 = 2.0;

struct Rule {
    stat_ref: &'static str,
    remove: bool,
    disabled: Option<bool>,
    hidden_greedy: bool,
    explosives_room: bool,
}

const fn rule(
    stat_ref: &'static str,
    remove: bool,
    disabled: Option<bool>,
    hidden_greedy: bool,
    explosives_room: bool,
) -> Rule {
    Rule {
        stat_ref,
        remove,
        disabled,
        hidden_greedy,
        explosives_room,
    }
}

const RULES: &[Rule] = &[
    rule("Has Room: Banquet Hall", true, None, false, false),
    rule("Has Room: Antechamber", true, None, false, false),
    rule("Has Room: Passageways", true, None, false, false),
    rule("Has Room: Cloister", true, None, false, false),
    rule("Has Room: Tunnels", true, None, false, false),
    rule("Has Room: Cellar", true, None, false, false),
    rule("Has Room: Chasm", true, None, false, false),
    rule("Has Room: Halls", true, None, false, false),
    rule("Has Room: Tombs", true, None, false, false),
    rule("Has Room: Pits", true, None, false, false),
    rule(
        "Has Room: Shrine of Empowerment (Tier 1)",
        true,
        None,
        false,
        false,
    ),
    rule(
        "Has Room: Sanctum of Unity (Tier 2)",
        true,
        None,
        false,
        false,
    ),
    rule("Has Room: Temple Nexus (Tier 3)", true, None, false, false),
    rule(
        "Has Room: Explosives Room (Tier 1)",
        true,
        None,
        false,
        true,
    ),
    rule("Has Room: Demolition Lab (Tier 2)", true, None, false, true),
    rule(
        "Has Room: Shrine of Unmaking (Tier 3)",
        true,
        None,
        false,
        true,
    ),
    rule(
        "Has Room: Apex of Atzoatl",
        false,
        Some(false),
        false,
        false,
    ),
    rule(
        "Has Room: Cradle of Creation (Tier 3)",
        false,
        Some(false),
        false,
        false,
    ),
    rule(
        "Has Room: Corruption Chamber (Tier 1)",
        true,
        None,
        false,
        false,
    ),
    rule(
        "Has Room: Catalyst of Corruption (Tier 2)",
        true,
        None,
        false,
        false,
    ),
    rule(
        "Has Room: Locus of Corruption (Tier 3)",
        false,
        Some(false),
        false,
        false,
    ),
    rule(
        "Has Room: Gemcutter's Workshop (Tier 1)",
        true,
        None,
        false,
        false,
    ),
    rule(
        "Has Room: Department of Thaumaturgy (Tier 2)",
        true,
        None,
        false,
        false,
    ),
    rule(
        "Has Room: Doryani's Institute (Tier 3)",
        false,
        Some(false),
        false,
        false,
    ),
    rule(
        "Has Room: Sacrificial Chamber (Tier 1)",
        true,
        None,
        false,
        false,
    ),
    rule(
        "Has Room: Hall of Offerings (Tier 2)",
        true,
        None,
        false,
        false,
    ),
    rule(
        "Has Room: Apex of Ascension (Tier 3)",
        false,
        Some(false),
        false,
        false,
    ),
    rule("Has Room: Vault (Tier 1)", false, None, true, false),
    rule("Has Room: Treasury (Tier 2)", false, None, false, false),
    rule(
        "Has Room: Wealth of the Vaal (Tier 3)",
        false,
        Some(false),
        false,
        false,
    ),
    rule(
        "Has Room: Surveyor's Study (Tier 1)",
        false,
        None,
        true,
        false,
    ),
    rule(
        "Has Room: Office of Cartography (Tier 2)",
        false,
        None,
        false,
        false,
    ),
    rule(
        "Has Room: Atlas of Worlds (Tier 3)",
        false,
        Some(false),
        false,
        false,
    ),
    rule(
        "Has Room: Hall of Mettle (Tier 1)",
        false,
        None,
        true,
        false,
    ),
    rule(
        "Has Room: Hall of Heroes (Tier 2)",
        false,
        None,
        false,
        false,
    ),
    rule(
        "Has Room: Hall of Legends (Tier 3)",
        false,
        None,
        false,
        false,
    ),
    rule("Has Room: Storage Room (Tier 1)", true, None, false, false),
    rule("Has Room: Warehouses (Tier 2)", false, None, true, false),
    rule(
        "Has Room: Museum of Artefacts (Tier 3)",
        false,
        None,
        false,
        false,
    ),
    rule("Has Room: Guardhouse (Tier 1)", true, None, false, false),
    rule("Has Room: Barracks (Tier 2)", false, None, true, false),
    rule("Has Room: Hall of War (Tier 3)", false, None, false, false),
    rule("Has Room: Workshop (Tier 1)", true, None, false, false),
    rule(
        "Has Room: Engineering Department (Tier 2)",
        false,
        None,
        true,
        false,
    ),
    rule("Has Room: Factory (Tier 3)", false, None, false, false),
    rule("Has Room: Torment Cells (Tier 1)", true, None, false, false),
    rule("Has Room: Torture Cages (Tier 2)", false, None, true, false),
    rule("Has Room: Sadist's Den (Tier 3)", false, None, false, false),
    rule(
        "Has Room: Strongbox Chamber (Tier 1)",
        true,
        None,
        false,
        false,
    ),
    rule("Has Room: Hall of Locks (Tier 2)", false, None, true, false),
    rule(
        "Has Room: Court of Sealed Death (Tier 3)",
        false,
        None,
        false,
        false,
    ),
    rule(
        "Has Room: Jeweller's Workshop (Tier 1)",
        true,
        None,
        false,
        false,
    ),
    rule(
        "Has Room: Jewellery Forge (Tier 2)",
        false,
        None,
        true,
        false,
    ),
    rule(
        "Has Room: Glittering Halls (Tier 3)",
        false,
        None,
        false,
        false,
    ),
    rule(
        "Has Room: Anomaly Research Lab (Tier 1)",
        true,
        None,
        false,
        false,
    ),
    rule(
        "Has Room: Breach Containment Chamber (Tier 2)",
        false,
        None,
        true,
        false,
    ),
    rule(
        "Has Room: House of the Others (Tier 3)",
        false,
        None,
        false,
        false,
    ),
    rule(
        "Has Room: Tempest Generator (Tier 1)",
        true,
        None,
        false,
        false,
    ),
    rule(
        "Has Room: Hurricane Engine (Tier 2)",
        true,
        None,
        false,
        false,
    ),
    rule(
        "Has Room: Storm of Corruption (Tier 3)",
        false,
        None,
        true,
        false,
    ),
    rule(
        "Has Room: Armourer's Workshop (Tier 1)",
        true,
        None,
        false,
        false,
    ),
    rule("Has Room: Armoury (Tier 2)", true, None, false, false),
    rule(
        "Has Room: Chamber of Iron (Tier 3)",
        false,
        None,
        true,
        false,
    ),
    rule("Has Room: Sparring Room (Tier 1)", true, None, false, false),
    rule(
        "Has Room: Arena of Valour (Tier 2)",
        true,
        None,
        false,
        false,
    ),
    rule(
        "Has Room: Hall of Champions (Tier 3)",
        false,
        None,
        true,
        false,
    ),
    rule("Has Room: Poison Garden (Tier 1)", true, None, false, false),
    rule(
        "Has Room: Cultivar Chamber (Tier 2)",
        true,
        None,
        false,
        false,
    ),
    rule("Has Room: Toxic Grove (Tier 3)", false, None, true, false),
    rule("Has Room: Hatchery (Tier 1)", true, None, false, false),
    rule("Has Room: Automaton Lab (Tier 2)", true, None, false, false),
    rule(
        "Has Room: Hybridisation Chamber (Tier 3)",
        false,
        None,
        true,
        false,
    ),
    rule("Has Room: Trap Workshop (Tier 1)", true, None, false, false),
    rule(
        "Has Room: Temple Defense Workshop (Tier 2)",
        true,
        None,
        false,
        false,
    ),
    rule(
        "Has Room: Defense Research Lab (Tier 3)",
        false,
        None,
        true,
        false,
    ),
    rule(
        "Has Room: Flame Workshop (Tier 1)",
        true,
        None,
        false,
        false,
    ),
    rule("Has Room: Royal Forge (Tier 2)", true, None, false, false),
    rule(
        "Has Room: Crucible of Flame (Tier 3)",
        false,
        None,
        true,
        false,
    ),
    rule(
        "Has Room: Lightning Workshop (Tier 1)",
        true,
        None,
        false,
        false,
    ),
    rule("Has Room: Grand Reactor (Tier 2)", true, None, false, false),
    rule(
        "Has Room: Conduit of Lightning (Tier 3)",
        false,
        None,
        true,
        false,
    ),
    rule(
        "Has Room: Pools of Restoration (Tier 1)",
        true,
        None,
        false,
        false,
    ),
    rule(
        "Has Room: Sanctum of Vitality (Tier 2)",
        true,
        None,
        false,
        false,
    ),
    rule(
        "Has Room: Sanctum of Immortality (Tier 3)",
        false,
        None,
        true,
        false,
    ),
];

fn option_value(filter: &StatFilter) -> Result<f64, Thrown> {
    filter
        .option
        .map(|o| o.value)
        .ok_or(Thrown("room filter without option"))
}

/// `applyRules`.
///
/// # Errors
///
/// Where APT's code would throw.
pub fn apply_rules(filters: &mut Vec<StatFilter>) -> Result<(), Thrown> {
    for filter in filters.iter_mut() {
        filter.disabled = true;
    }

    let mut has_explosives = false;
    for rule in RULES.iter().filter(|r| r.explosives_room) {
        for filter in filters.iter().filter(|f| f.stat_ref == rule.stat_ref) {
            #[allow(clippy::float_cmp, reason = "room states are 1 or 2")]
            if option_value(filter)? == OPEN {
                has_explosives = true;
            }
        }
    }

    for rule in RULES {
        let Some(index) = filters.iter().position(|f| f.stat_ref == rule.stat_ref) else {
            continue;
        };
        #[allow(clippy::float_cmp, reason = "room states are 1 or 2")]
        let is_obstructed = option_value(&filters[index])? == OBSTRUCTED;
        if rule.remove || (is_obstructed && !has_explosives) {
            filters.remove(index);
            continue;
        }
        let filter = &mut filters[index];
        if rule.hidden_greedy {
            filter.hidden = Some(HIDDEN_GREEDY.to_owned());
        }
        if let Some(disabled) = rule.disabled {
            filter.disabled = disabled;
        }
        if is_obstructed {
            // search both Obstructed and Open rooms
            filter.option = None;
        }
    }
    Ok(())
}
