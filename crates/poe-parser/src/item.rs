//! Types of a parsed item, port of `renderer/src/parser/ParsedItem.ts` and `meta.ts`.

use crate::modifiers::{ModifierType, ParsedModifier, StatCalculated};
use crate::ser;
use crate::stat_translations::ParsedStat;
use poe_data::BaseType;
use serde::Serialize;

/// `ItemRarity`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum ItemRarity {
    Normal,
    Magic,
    Rare,
    Unique,
}

/// `ItemInfluence`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum ItemInfluence {
    Crusader,
    Elder,
    Hunter,
    Redeemer,
    Shaper,
    Warlord,
}

macro_rules! item_categories {
    ($($variant:ident = $name:literal,)*) => {
        /// `ItemCategory`.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
        pub enum ItemCategory {
            $(#[serde(rename = $name)] $variant,)*
        }

        impl ItemCategory {
            /// The category as APT writes it (`"One-Handed Axe"`).
            #[must_use]
            pub fn as_str(self) -> &'static str {
                match self { $(Self::$variant => $name,)* }
            }

            /// The category named `name`, as found in `items.ndjson`.
            #[must_use]
            pub fn from_name(name: &str) -> Option<Self> {
                match name { $($name => Some(Self::$variant),)* _ => None }
            }
        }
    };
}

item_categories! {
    Map = "Map",
    CapturedBeast = "Captured Beast",
    MetamorphSample = "Metamorph Sample",
    Helmet = "Helmet",
    BodyArmour = "Body Armour",
    Gloves = "Gloves",
    Boots = "Boots",
    Shield = "Shield",
    Amulet = "Amulet",
    Belt = "Belt",
    Ring = "Ring",
    Flask = "Flask",
    AbyssJewel = "Abyss Jewel",
    Jewel = "Jewel",
    Quiver = "Quiver",
    Claw = "Claw",
    Bow = "Bow",
    Sceptre = "Sceptre",
    Wand = "Wand",
    FishingRod = "Fishing Rod",
    Staff = "Staff",
    Warstaff = "Warstaff",
    Dagger = "Dagger",
    RuneDagger = "Rune Dagger",
    OneHandedAxe = "One-Handed Axe",
    TwoHandedAxe = "Two-Handed Axe",
    OneHandedMace = "One-Handed Mace",
    TwoHandedMace = "Two-Handed Mace",
    OneHandedSword = "One-Handed Sword",
    TwoHandedSword = "Two-Handed Sword",
    ClusterJewel = "Cluster Jewel",
    HeistBlueprint = "Heist Blueprint",
    HeistContract = "Heist Contract",
    HeistTool = "Heist Tool",
    HeistBrooch = "Heist Brooch",
    HeistGear = "Heist Gear",
    HeistCloak = "Heist Cloak",
    Trinket = "Trinket",
    Invitation = "Invitation",
    ExpeditionLogbook = "Expedition Logbook",
    Gem = "Gem",
    Currency = "Currency",
    DivinationCard = "Divination Card",
    Voidstone = "Voidstone",
    Sentinel = "Sentinel",
    MemoryLine = "Memory Line",
    SanctumRelic = "Sanctum Relic",
    Tincture = "Tincture",
    Charm = "Charm",
    Idol = "Idol",
    Graft = "Graft",
    Chart = "Chart",
    MercenaryWarrant = "Mercenary Warrant",
    UpperLimbViscera = "Upper Limb Viscera",
    LowerLimbViscera = "Lower Limb Viscera",
    HeadViscera = "Head Viscera",
    TorsoViscera = "Torso Viscera",
}

use ItemCategory as C;

/// `WEAPON_ONE_HANDED_MELEE`.
pub const WEAPON_ONE_HANDED_MELEE: &[ItemCategory] = &[
    C::OneHandedAxe,
    C::OneHandedMace,
    C::OneHandedSword,
    C::Claw,
    C::Dagger,
    C::RuneDagger,
    C::Sceptre,
];
/// `WEAPON_ONE_HANDED`.
pub const WEAPON_ONE_HANDED: &[ItemCategory] = &[
    C::Wand,
    C::OneHandedAxe,
    C::OneHandedMace,
    C::OneHandedSword,
    C::Claw,
    C::Dagger,
    C::RuneDagger,
    C::Sceptre,
];
/// `WEAPONE_TWO_HANDED_MELEE`.
pub const WEAPON_TWO_HANDED_MELEE: &[ItemCategory] = &[
    C::TwoHandedAxe,
    C::TwoHandedMace,
    C::TwoHandedSword,
    C::Staff,
    C::Warstaff,
];
/// `WEAPON`.
pub const WEAPON: &[ItemCategory] = &[
    C::FishingRod,
    C::Bow,
    C::Wand,
    C::OneHandedAxe,
    C::OneHandedMace,
    C::OneHandedSword,
    C::Claw,
    C::Dagger,
    C::RuneDagger,
    C::Sceptre,
    C::TwoHandedAxe,
    C::TwoHandedMace,
    C::TwoHandedSword,
    C::Staff,
    C::Warstaff,
];
/// `ARMOUR`.
pub const ARMOUR: &[ItemCategory] = &[C::BodyArmour, C::Boots, C::Gloves, C::Helmet, C::Shield];
/// `JEWELLERY`.
pub const JEWELLERY: &[ItemCategory] = &[C::Amulet, C::Belt, C::Ring];
/// `HEIST_EQUIPMENT`.
pub const HEIST_EQUIPMENT: &[ItemCategory] =
    &[C::HeistTool, C::HeistBrooch, C::HeistGear, C::HeistCloak];
/// `MAGIC_ONLY_OR_UNIQUE_ITEM`.
pub const MAGIC_ONLY_OR_UNIQUE_ITEM: &[ItemCategory] = &[
    C::Flask,
    C::Tincture,
    C::Voidstone,
    C::SanctumRelic,
    C::Charm,
];
/// `CONSUMABLE_CRAFTABLE_ITEM`.
pub const CONSUMABLE_CRAFTABLE_ITEM: &[ItemCategory] = &[
    C::Map,
    C::HeistBlueprint,
    C::HeistContract,
    C::Invitation,
    C::MemoryLine,
    C::ExpeditionLogbook,
    C::Chart,
];

/// `ParsedItem['heistBlueprint']`.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HeistBlueprint {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wings_revealed: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wings_total: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target: Option<&'static str>,
}

/// `ParsedItem['heistContract']`.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HeistContract {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub required_job: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub job_level: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target_value: Option<&'static str>,
}

/// `ParsedItem['sockets']`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Sockets {
    /// Only 5 or 6.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub linked: Option<u8>,
    pub white: usize,
}

/// `ParsedItem['stackSize']`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct StackSize {
    pub value: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max: Option<f64>,
}

/// `ParsedItem['isCorrupted']`.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Corrupted {
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub twice: bool,
}

/// `ParsedItem['unknownModifiers'][number]`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct UnknownModifier {
    pub text: String,
    #[serde(rename = "type")]
    pub mod_type: ModifierType,
}

#[allow(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde's skip_serializing_if signature"
)]
fn is_false(b: &bool) -> bool {
    !*b
}

/// `ParsedItem`, with the parser's extra fields (`name`, `baseType`, `infoVariants`), which APT
/// leaves on the returned object.
#[allow(
    clippy::struct_excessive_bools,
    reason = "mirrors APT's ParsedItem flags"
)]
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ParsedItem {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rarity: Option<ItemRarity>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub item_level: Option<f64>,

    #[serde(rename = "armourAR", skip_serializing_if = "Option::is_none")]
    pub armour_ar: Option<f64>,
    #[serde(rename = "armourEV", skip_serializing_if = "Option::is_none")]
    pub armour_ev: Option<f64>,
    #[serde(rename = "armourES", skip_serializing_if = "Option::is_none")]
    pub armour_es: Option<f64>,
    #[serde(rename = "armourWARD", skip_serializing_if = "Option::is_none")]
    pub armour_ward: Option<f64>,
    #[serde(rename = "armourBLOCK", skip_serializing_if = "Option::is_none")]
    pub armour_block: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub base_percentile: Option<f64>,
    #[serde(rename = "weaponCRIT", skip_serializing_if = "Option::is_none")]
    pub weapon_crit: Option<f64>,
    #[serde(rename = "weaponAS", skip_serializing_if = "Option::is_none")]
    pub weapon_as: Option<f64>,
    #[serde(rename = "weaponPHYSICAL", skip_serializing_if = "Option::is_none")]
    pub weapon_physical: Option<f64>,
    #[serde(rename = "weaponELEMENTAL", skip_serializing_if = "Option::is_none")]
    pub weapon_elemental: Option<f64>,

    #[serde(
        serialize_with = "ser::opt_base",
        skip_serializing_if = "Option::is_none"
    )]
    pub map_area: Option<BaseType>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub area_level: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub area_item_quantity: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub area_atlas_drops: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub area_item_rarity: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub area_pack_size: Option<f64>,
    #[serde(
        serialize_with = "ser::opt_base",
        skip_serializing_if = "Option::is_none"
    )]
    pub map_completion_reward: Option<BaseType>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub map_tier: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub map_more_maps: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub map_more_threads: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub map_more_currency: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub map_more_div_cards: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub heist_blueprint: Option<HeistBlueprint>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub heist_contract: Option<HeistContract>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub logbook_area_mods: Option<Vec<Vec<ParsedModifier>>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chart_sulphur: Option<f64>,

    #[serde(skip_serializing_if = "Option::is_none")]
    pub gem_level: Option<f64>,
    #[serde(
        serialize_with = "ser::opt_base",
        skip_serializing_if = "Option::is_none"
    )]
    pub vaal_gem: Option<BaseType>,
    #[serde(skip_serializing_if = "is_false")]
    pub imbued_gem: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stored_experience: Option<f64>,
    #[serde(
        serialize_with = "ser::opt_base",
        skip_serializing_if = "Option::is_none"
    )]
    pub mercenary_build: Option<BaseType>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mercenary_skills: Option<Vec<Vec<ParsedStat>>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub talisman_tier: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub memory_strands: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub quality: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sockets: Option<Sockets>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stack_size: Option<StackSize>,
    pub is_unidentified: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub is_corrupted: Option<Corrupted>,
    #[serde(skip_serializing_if = "is_false")]
    pub is_unmodifiable: bool,
    #[serde(skip_serializing_if = "is_false")]
    pub is_mirrored: bool,
    #[serde(skip_serializing_if = "is_false")]
    pub is_split: bool,
    pub influences: Vec<ItemInfluence>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sentinel_charge: Option<f64>,
    #[serde(skip_serializing_if = "is_false")]
    pub is_synthesised: bool,
    #[serde(skip_serializing_if = "is_false")]
    pub is_fractured: bool,
    #[serde(skip_serializing_if = "is_false")]
    pub is_veiled: bool,
    #[serde(skip_serializing_if = "is_false")]
    pub is_foil: bool,
    #[serde(skip_serializing_if = "is_false")]
    pub is_foulborn: bool,
    #[serde(skip_serializing_if = "is_false")]
    pub is_vestigial: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dust_equivalent: Option<f64>,
    pub stats_by_type: Vec<StatCalculated>,
    pub new_mods: Vec<ParsedModifier>,
    pub unknown_modifiers: Vec<UnknownModifier>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub category: Option<ItemCategory>,
    #[serde(serialize_with = "ser::base")]
    pub info: BaseType,
    #[serde(
        serialize_with = "ser::opt_base",
        skip_serializing_if = "Option::is_none"
    )]
    pub unique_base: Option<BaseType>,
    pub raw_text: String,

    /// Name line of the item (after the parser's normalisations).
    pub name: String,
    /// Base type line of the item, when the item has one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub base_type: Option<String>,
    /// Every database entry matching the item; `info` is the one picked.
    #[serde(serialize_with = "ser::bases")]
    pub info_variants: Vec<BaseType>,
}

impl ParsedItem {
    /// Whether the item's category is one of `set`.
    #[must_use]
    pub fn category_in(&self, set: &[ItemCategory]) -> bool {
        self.category.is_some_and(|c| set.contains(&c))
    }
}
