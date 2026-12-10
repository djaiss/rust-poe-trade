//! Records of `items.ndjson` and `stats.ndjson`, port of
//! `renderer/src/assets/data/interfaces.ts`.

use serde::Deserialize;
use std::collections::BTreeMap;

/// `BaseType['namespace']`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Namespace {
    DivinationCard,
    CapturedBeast,
    Unique,
    #[default]
    Item,
    Gem,
    Area,
    MercenaryBuild,
}

impl Namespace {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::DivinationCard => "DIVINATION_CARD",
            Self::CapturedBeast => "CAPTURED_BEAST",
            Self::Unique => "UNIQUE",
            Self::Item => "ITEM",
            Self::Gem => "GEM",
            Self::Area => "AREA",
            Self::MercenaryBuild => "MERCENARY_BUILD",
        }
    }
}

/// `BaseType`: one line of `items.ndjson`.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BaseType {
    pub name: String,
    pub ref_name: String,
    pub namespace: Namespace,
    pub icon: String,
    pub w: Option<u8>,
    pub h: Option<u8>,
    pub trade_tag: Option<String>,
    #[serde(default)]
    pub exchangeable: bool,
    pub trade_disc: Option<String>,
    pub disc: Option<Disc>,
    pub craftable: Option<Craftable>,
    pub unique: Option<UniqueInfo>,
    pub area: Option<AreaInfo>,
    pub gem: Option<GemInfo>,
    pub armour: Option<ArmourInfo>,
    /// `string | MercenaryBuild`, kept raw: only used by mercenary items.
    pub mercenary_build: Option<serde_json::Value>,
    /// Alternate quality names of a gem (`altQuality`), when present.
    pub alt_quality: Option<Vec<String>>,
}

/// `BaseType['disc']`: how to tell apart items sharing a name.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Disc {
    #[serde(default, rename = "propAR")]
    pub prop_ar: bool,
    #[serde(default, rename = "propEV")]
    pub prop_ev: bool,
    #[serde(default, rename = "propES")]
    pub prop_es: bool,
    pub has_implicit: Option<StatRef>,
    pub has_explicit: Option<StatRef>,
    pub section_text: Option<String>,
    pub map_tier: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct StatRef {
    #[serde(rename = "ref")]
    pub stat_ref: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Craftable {
    /// An `ItemCategory` value of the parser.
    pub category: String,
    #[serde(default)]
    pub corrupted: bool,
    #[serde(default)]
    pub unique_only: bool,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UniqueInfo {
    pub base: String,
    pub fixed_stats: Option<Vec<String>>,
    pub disenchant_value: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct AreaInfo {
    pub screenshot: Option<String>,
    #[serde(default)]
    pub special: bool,
    #[serde(default)]
    pub blighted: bool,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GemInfo {
    #[serde(default)]
    pub vaal: bool,
    #[serde(default)]
    pub transfigured: bool,
    pub normal_variant: Option<String>,
    pub max_level: u8,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct ArmourInfo {
    pub ar: Option<[f64; 2]>,
    pub ev: Option<[f64; 2]>,
    pub es: Option<[f64; 2]>,
    pub ward: Option<[f64; 2]>,
}

/// `StatMatcher`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct StatMatcher {
    pub string: String,
    pub advanced: Option<String>,
    #[serde(default)]
    pub negate: bool,
    pub value: Option<f64>,
}

/// `StatBetter`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatBetter {
    NegativeRoll,
    PositiveRoll,
    NotComparable,
}

impl<'de> Deserialize<'de> for StatBetter {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        match i8::deserialize(d)? {
            -1 => Ok(Self::NegativeRoll),
            1 => Ok(Self::PositiveRoll),
            0 => Ok(Self::NotComparable),
            other => Err(serde::de::Error::custom(format!(
                "invalid StatBetter {other}"
            ))),
        }
    }
}

/// `Stat`: a stat of `stats.ndjson`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Stat {
    #[serde(rename = "ref")]
    pub stat_ref: String,
    #[serde(default)]
    pub dp: bool,
    pub matchers: Vec<StatMatcher>,
    pub better: StatBetter,
    pub mod_family: Option<Vec<String>>,
    pub reminder_text: Option<String>,
    pub from_area_mods: Option<String>,
    pub anointments: Option<Vec<Anointment>>,
    /// Kept raw: only used by mercenary items.
    pub mercenary: Option<serde_json::Value>,
    pub jewellery_quality: Option<JewelleryQuality>,
    pub trade: StatTrade,
}

impl Stat {
    /// Whether one of the matchers is `match_str` (simple or advanced form).
    #[must_use]
    pub fn has_matcher(&self, match_str: &str) -> bool {
        self.matchers
            .iter()
            .any(|m| m.string == match_str || m.advanced.as_deref() == Some(match_str))
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Anointment {
    pub roll: f64,
    pub oils: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct JewelleryQuality {
    pub catalyst: String,
}

/// `Stat['trade']`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct StatTrade {
    #[serde(default)]
    pub inverted: bool,
    #[serde(default)]
    pub option: bool,
    /// Trade stat ids by modifier type (`explicit`, `implicit`, `pseudo`…).
    pub ids: BTreeMap<String, Vec<String>>,
}

/// `StatGroupResolver`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "strat", rename_all = "kebab-case")]
pub enum StatGroupResolver {
    Select { test: Vec<Option<String>> },
    TrivialMerge,
    PercentMerge { kind: Vec<String> },
    FlagMerge { kind: Vec<String> },
}

/// `StatGroup`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct StatGroup {
    pub resolve: StatGroupResolver,
    pub stats: Vec<Stat>,
}

/// `StatOrGroup`: one line of `stats.ndjson`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(untagged)]
pub enum StatOrGroup {
    Group(StatGroup),
    Stat(Box<Stat>),
}

impl StatOrGroup {
    /// The stats of the line: the group's stats, or the single stat.
    #[must_use]
    pub fn stats(&self) -> &[Stat] {
        match self {
            Self::Group(group) => &group.stats,
            Self::Stat(stat) => std::slice::from_ref(stat),
        }
    }

    #[must_use]
    pub fn into_stats(self) -> Vec<Stat> {
        match self {
            Self::Group(group) => group.stats,
            Self::Stat(stat) => vec![*stat],
        }
    }
}
