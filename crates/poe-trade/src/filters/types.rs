//! Filters of a price check, port of `renderer/src/web/price-check/filters/interfaces.ts`.

use poe_parser::ItemCategory;
use poe_parser::ItemInfluence;
use poe_parser::Thrown;
use poe_parser::modifiers::{ModifierMechanic, ModifierType, StatSource};
use serde::Serialize;
use std::sync::atomic::{AtomicU64, Ordering};

/// `FilterPreset`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FilterPreset {
    pub id: String,
    pub filters: ItemFilters,
    pub stats: Vec<FilterOrGroup>,
}

/// `SearchFilter` (with its optional `sub` filter).
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchFilter {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name_trade: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub base_type: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub base_type_trade: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub discriminator_trade: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub category: Option<ItemCategory>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sub: Option<Box<SearchFilter>>,
    /// Present on `searchRelaxed` and `sub` only.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub disabled: Option<bool>,
}

/// `FilterNumeric`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FilterNumeric {
    pub value: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max: Option<f64>,
    pub disabled: bool,
}

impl FilterNumeric {
    #[must_use]
    pub fn new(value: f64, disabled: bool) -> Self {
        Self {
            value,
            max: None,
            disabled,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ValueFilter<T> {
    pub value: T,
    pub disabled: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CorruptedFilter {
    pub value: bool,
    pub twice: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exact: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Disabled {
    pub disabled: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct HiddenFilter {
    pub disabled: bool,
    pub hidden: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BoolValue {
    pub value: bool,
}

/// `mapBlighted.value`: `'Blighted' | 'Blight-ravaged' | false`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub enum MapBlighted {
    Kind(&'static str),
    No(bool),
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MapBlightedFilter {
    pub value: MapBlighted,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NameFilter {
    pub name: String,
    pub name_trade: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VeiledFilter {
    pub stat_refs: Vec<String>,
    pub disabled: bool,
}

/// `collapseListings`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum CollapseListings {
    Api,
    App,
}

/// `ItemFilters['trade']`.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[allow(clippy::struct_excessive_bools, reason = "mirrors APT's filter flags")]
pub struct TradeFilters {
    pub offline: bool,
    pub online_in_league: bool,
    pub merchant_only: bool,
    pub listed: Option<String>,
    pub currency: Option<String>,
    pub league: String,
    pub collapse_listings: CollapseListings,
    pub collapse_merchant: bool,
}

/// `ItemFilters`.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemFilters {
    pub search_exact: SearchFilter,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub search_relaxed: Option<SearchFilter>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rarity: Option<ValueFilter<&'static str>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub linked_sockets: Option<FilterNumeric>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub white_sockets: Option<FilterNumeric>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub corrupted: Option<CorruptedFilter>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fractured: Option<BoolValue>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub imbued_gem: Option<Disabled>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mirrored: Option<HiddenFilter>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub split: Option<HiddenFilter>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub not_catalysed: Option<Disabled>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub foil: Option<Disabled>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub foulborn: Option<BoolValue>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vestigial: Option<BoolValue>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub influences: Option<Vec<ValueFilter<ItemInfluence>>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub quality: Option<FilterNumeric>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gem_level: Option<FilterNumeric>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub map_tier: Option<FilterNumeric>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub map_blighted: Option<MapBlightedFilter>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub map_completion_reward: Option<NameFilter>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub item_level: Option<FilterNumeric>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stack_size: Option<FilterNumeric>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unidentified: Option<ValueFilter<bool>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub veiled: Option<VeiledFilter>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub area_level: Option<FilterNumeric>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sentinel_charge: Option<FilterNumeric>,
    pub trade: TradeFilters,
}

/// `FilterTag`: a modifier type, a modifier mechanic or one of the extra tags.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub enum FilterTag {
    Type(ModifierType),
    Mechanic(ModifierMechanic),
    Extra(FilterTagExtra),
}

impl FilterTag {
    pub const EXPLICIT: Self = Self::Type(ModifierType::Explicit);
    pub const IMPLICIT: Self = Self::Type(ModifierType::Implicit);
    pub const PSEUDO: Self = Self::Type(ModifierType::Pseudo);
    pub const ENCHANT: Self = Self::Type(ModifierType::Enchant);
    pub const FRACTURED: Self = Self::Type(ModifierType::Fractured);
    pub const VARIANT: Self = Self::Extra(FilterTagExtra::Variant);
    pub const PROPERTY: Self = Self::Extra(FilterTagExtra::Property);
    pub const BRICK: Self = Self::Extra(FilterTagExtra::Brick);
    pub const FILTER_GROUP: Self = Self::Extra(FilterTagExtra::FilterGroup);
}

/// `FilterTagExtra`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum FilterTagExtra {
    Variant,
    Property,
    Brick,
    MercenaryPrimary,
    MercenarySecondary,
    MercenaryUtility,
    MercenarySupport,
    FilterGroup,
}

/// `StatFilter['roll']`.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FilterRoll {
    pub value: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max: Option<f64>,
    pub default: MinMax,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bounds: Option<MinMax>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub trade_invert: Option<bool>,
    pub dp: bool,
    pub is_negated: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub goodness: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct MinMax {
    pub min: f64,
    pub max: f64,
}

/// `StatFilter['mercenary']`.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MercenaryInfo {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tier: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_tier: Option<bool>,
}

/// `StatFilter`.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StatFilter {
    /// Identity of the filter (APT compares filter objects by reference).
    #[serde(skip)]
    pub uid: u64,
    /// `undefined` in APT when the stat has no trade id for the modifier type.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub trade_id: Option<Vec<String>>,
    pub stat_ref: String,
    pub text: String,
    pub tag: FilterTag,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub oils: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mercenary: Option<MercenaryInfo>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reminder_text: Option<String>,
    pub sources: Vec<StatSource>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub not: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub roll: Option<FilterRoll>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub option: Option<OptionValue>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hidden: Option<String>,
    pub disabled: bool,
}

static NEXT_UID: AtomicU64 = AtomicU64::new(1);

impl StatFilter {
    /// A filter without roll, option or extra information.
    #[must_use]
    pub fn new(
        trade_id: Option<Vec<String>>,
        stat_ref: impl Into<String>,
        text: impl Into<String>,
        tag: FilterTag,
        disabled: bool,
    ) -> Self {
        Self {
            uid: NEXT_UID.fetch_add(1, Ordering::Relaxed),
            trade_id,
            stat_ref: stat_ref.into(),
            text: text.into(),
            tag,
            oils: None,
            mercenary: None,
            reminder_text: None,
            sources: Vec::new(),
            not: false,
            roll: None,
            option: None,
            hidden: None,
            disabled,
        }
    }

    /// `filter.tradeId[0]`: throws in APT when `tradeId` is `undefined`.
    ///
    /// # Errors
    ///
    /// When the filter has no trade id list.
    pub fn first_trade_id(&self) -> Result<Option<&str>, Thrown> {
        self.trade_id
            .as_ref()
            .map(|ids| ids.first().map(String::as_str))
            .ok_or(Thrown("filter without trade id"))
    }

    #[must_use]
    pub fn is_tag(&self, tag: FilterTag) -> bool {
        self.tag == tag
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct OptionValue {
    pub value: f64,
}

/// `FilterGroup['group']`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum GroupKind {
    Not,
    One,
    Mercenary,
}

/// `FilterGroup`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FilterGroup {
    pub group: GroupKind,
    pub expanded: bool,
    pub meta: StatFilter,
    pub stats: Vec<StatFilter>,
}

/// `FilterOrGroup`.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
pub enum FilterOrGroup {
    Filter(StatFilter),
    Group(FilterGroup),
}

impl FilterOrGroup {
    /// Whether the filter, or the group's meta filter, is enabled.
    #[must_use]
    pub fn is_enabled(&self) -> bool {
        match self {
            Self::Filter(f) => !f.disabled,
            Self::Group(g) => !g.meta.disabled,
        }
    }
}

/// `INTERNAL_TRADE_IDS`: filter ids that are not trade stat ids.
pub const INTERNAL_TRADE_IDS: &[&str] = &[
    "item.not_group",
    "item.count_one_group",
    "item.base_percentile",
    "item.memory_strands",
    "item.armour",
    "item.evasion_rating",
    "item.energy_shield",
    "item.ward",
    "item.block",
    "item.total_dps",
    "item.physical_dps",
    "item.elemental_dps",
    "item.crit",
    "item.aps",
    "item.has_empty_modifier",
    "item.mercenary_6link",
    "item.map_item_quantity",
    "item.map_atlas_drops",
    "item.map_item_rarity",
    "item.map_pack_size",
    "item.heist_job_lockpicking",
    "item.heist_job_bruteforce",
    "item.heist_job_perception",
    "item.heist_job_demolition",
    "item.heist_job_counterthaumaturgy",
    "item.heist_job_trapdisarmament",
    "item.heist_job_agility",
    "item.heist_job_deception",
    "item.heist_job_engineering",
    "item.heist_target_priceless",
    "item.heist_wings_revealed",
    "item.heist_wings_total",
    "item.chart_sulphur",
    "item.stored_experience",
];
