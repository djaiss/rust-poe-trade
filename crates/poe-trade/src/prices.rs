//! poe.ninja reference prices, port of `renderer/src/web/background/Prices.ts` and
//! `price-check/trends/getDetailsId.ts`.

use crate::filters::item_filters::{SPECIAL_SUPPORT_GEM, floor_to_bracket};
use poe_data::Namespace;
use poe_parser::ParsedItem;
use poe_parser::item::{ARMOUR, ItemCategory, ItemRarity, JEWELLERY, WEAPON};
use poe_parser::modifiers::ModifierType;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use unicode_normalization::UnicodeNormalization;

/// `RETRY_INTERVAL_MS`, `UPDATE_INTERVAL_MS` and `INTEREST_SPAN_MS` of `Prices.ts`, in seconds.
pub const RETRY_INTERVAL_S: u64 = 4 * 60;
pub const UPDATE_INTERVAL_S: u64 = 31 * 60;
pub const INTEREST_SPAN_S: u64 = 20 * 60;

/// The poe.ninja entry of an item (`getDetailsId`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct DetailsId {
    pub ns: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub variant: Option<String>,
}

impl DetailsId {
    fn new(ns: Namespace, name: &str, variant: Option<String>) -> Self {
        Self {
            ns: ns.as_str().to_owned(),
            name: name.to_owned(),
            variant,
        }
    }
}

/// `isValuableBasetype`.
#[must_use]
pub fn is_valuable_basetype(item: &ParsedItem) -> bool {
    if !matches!(
        item.rarity,
        Some(ItemRarity::Normal | ItemRarity::Magic | ItemRarity::Rare)
    ) || item.category.is_none()
    {
        return false;
    }
    item.category_in(JEWELLERY)
        || item.category_in(ARMOUR)
        || item.category_in(WEAPON)
        || item.category == Some(ItemCategory::Quiver)
}

fn variant(parts: &[Option<String>]) -> Option<String> {
    let parts: Vec<&str> = parts.iter().flatten().map(String::as_str).collect();
    (!parts.is_empty()).then(|| parts.join(", "))
}

/// JavaScript's `String(number)` for the integers of items.
fn js_number(v: f64) -> String {
    if v.fract() == 0.0 && v.abs() < 1e15 {
        format!("{v:.0}")
    } else {
        v.to_string()
    }
}

/// `getDetailsId`.
#[must_use]
pub fn details_id(item: &ParsedItem) -> Option<DetailsId> {
    let ns = item.info.namespace;
    let name = item.info.ref_name.as_str();
    if item.category == Some(ItemCategory::Gem) {
        return Some(for_skill_gem(item));
    }
    if item.category == Some(ItemCategory::Map) {
        let unique = item.rarity == Some(ItemRarity::Unique);
        let tier = if unique { None } else { item.map_tier };
        return Some(DetailsId::new(
            ns,
            name,
            variant(&[
                Some(format!("T{}", js_number(tier.unwrap_or(0.0)))),
                (!unique).then(|| {
                    if item.map_tier.is_some_and(|t| t != 0.0) {
                        "Gen-24"
                    } else {
                        "Atlas"
                    }
                    .to_owned()
                }),
            ]),
        ));
    }
    if item.rarity == Some(ItemRarity::Unique) {
        return for_unique_item(item);
    }
    if is_valuable_basetype(item) {
        return for_basetype(item);
    }
    if name == "Filled Coffin" {
        let stat = item.stats_by_type.first()?;
        let value = stat.sources.first()?.contributes.as_ref()?.value;
        let ilvl = item.item_level.unwrap_or(0.0);
        return Some(DetailsId::new(
            ns,
            &stat.stat.stat_ref.replacen('#', &js_number(value), 1),
            Some(js_number(floor_to_bracket(ilvl, &[1.0, 70.0, 80.0, 84.0]))),
        ));
    }
    Some(DetailsId::new(ns, name, None))
}

fn for_skill_gem(item: &ParsedItem) -> DetailsId {
    let name = item.info.ref_name.as_str();
    let special = SPECIAL_SUPPORT_GEM.contains(&name);
    let level = item.gem_level.unwrap_or(0.0);
    let mut v =
        if special || matches!(name, "Portal" | "Brand Recall" | "Blood and Sand") || level >= 20.0
        {
            js_number(level)
        } else {
            "1".to_owned()
        };
    let corrupted = item.is_corrupted.is_some();
    if let Some(quality) = item.quality.filter(|q| *q != 0.0)
        && !special
        && !(name == "Brand Recall" && corrupted)
    {
        let q = if (16.0..=20.0).contains(&quality) {
            20.0
        } else {
            quality
        };
        v.push('/');
        v.push_str(&js_number(q));
    }
    if corrupted && name != "Portal" {
        v.push('c');
    }
    DetailsId::new(item.info.namespace, name, Some(v))
}

fn for_basetype(item: &ParsedItem) -> Option<DetailsId> {
    if item.influences.len() > 1 {
        return None;
    }
    let ilvl = item.item_level.unwrap_or(0.0);
    Some(DetailsId::new(
        item.info.namespace,
        &item.info.ref_name,
        variant(&[
            Some(if ilvl >= 86.0 {
                "86+".to_owned()
            } else {
                js_number(ilvl)
            }),
            item.influences.first().and_then(|i| {
                serde_json::to_value(i)
                    .ok()
                    .and_then(|v| v.as_str().map(str::to_owned))
            }),
        ]),
    ))
}

fn for_unique_item(item: &ParsedItem) -> Option<DetailsId> {
    let base = item.unique_base.as_ref()?;
    Some(DetailsId::new(
        item.info.namespace,
        &item.info.ref_name,
        variant(&[
            unique_variant(item).map(str::to_owned),
            match item.category {
                Some(ItemCategory::Flask) => None,
                Some(ItemCategory::SanctumRelic) => Some("Relic".to_owned()),
                _ => Some(base.ref_name.clone()),
            },
            item.sockets
                .as_ref()
                .and_then(|s| s.linked)
                .map(|l| format!("{l}L")),
        ]),
    ))
}

fn has_stat(item: &ParsedItem, stat: &str) -> bool {
    item.stats_by_type.iter().any(|m| m.stat.stat_ref == stat)
}

fn roll_of(item: &ParsedItem, stat: &str, explicit: bool) -> Option<f64> {
    let m = item
        .stats_by_type
        .iter()
        .find(|m| m.stat.stat_ref == stat && (!explicit || m.mod_type == ModifierType::Explicit))?;
    Some(m.sources.first()?.contributes.as_ref()?.value)
}

/// `getUniqueVariant`: the first listed stat the item has decides.
#[allow(clippy::too_many_lines, reason = "the table of getUniqueVariant")]
fn unique_variant(item: &ParsedItem) -> Option<&'static str> {
    let has = |s: &str| has_stat(item, s);
    let first = |cases: &[(&'static str, &[&str])]| {
        cases
            .iter()
            .find(|(_, stats)| stats.iter().all(|s| has(s)))
            .map(|(v, _)| *v)
    };
    match item.info.ref_name.as_str() {
        "Vessel of Vinktar" => first(&[
            (
                "Added Attacks",
                &["Adds # to # Lightning Damage to Attacks during Flask effect"],
            ),
            (
                "Added Spells",
                &["Adds # to # Lightning Damage to Spells during Flask effect"],
            ),
            (
                "Penetration",
                &["Damage Penetrates #% Lightning Resistance during Flask effect"],
            ),
            (
                "Conversion",
                &["#% of Physical Damage Converted to Lightning during Flask effect"],
            ),
        ]),
        "Atziri's Splendour" => first(&[
            (
                "Armour/Evasion/ES",
                &["#% increased Armour, Evasion and Energy Shield"],
            ),
            (
                "Evasion/ES",
                &[
                    "#% increased Evasion and Energy Shield",
                    "+# to maximum Energy Shield",
                ],
            ),
            (
                "Evasion/ES/Life",
                &[
                    "#% increased Evasion and Energy Shield",
                    "+# to maximum Life",
                ],
            ),
            (
                "Armour/ES",
                &[
                    "#% increased Armour and Energy Shield",
                    "+# to maximum Energy Shield",
                ],
            ),
            (
                "Armour/ES/Life",
                &[
                    "#% increased Armour and Energy Shield",
                    "+# to maximum Life",
                ],
            ),
            (
                "Armour/Evasion",
                &["#% increased Armour and Evasion", "+# to maximum Life"],
            ),
            (
                "ES",
                &["+# to maximum Energy Shield", "#% increased Energy Shield"],
            ),
            (
                "Evasion",
                &["#% increased Evasion Rating", "+# to maximum Life"],
            ),
            ("Armour", &["#% increased Armour", "+# to maximum Life"]),
        ]),
        "Bubonic Trail" | "Lightpoacher" | "Shroud of the Lightless" | "Tombfist" => {
            match roll_of(item, "Has # Abyssal Sockets", true) {
                Some(2.0) => Some("2 Jewels"),
                Some(1.0) => Some("1 Jewel"),
                _ => None,
            }
        }
        "Volkuur's Guidance" => first(&[
            ("Cold", &["Adds # to # Cold Damage to Spells and Attacks"]),
            ("Fire", &["Adds # to # Fire Damage to Spells and Attacks"]),
            (
                "Lightning",
                &["Adds # to # Lightning Damage to Spells and Attacks"],
            ),
        ]),
        "Yriel's Fostering" => first(&[
            (
                "Maim",
                &[
                    "Projectiles from Attacks have #% chance to Maim on Hit while\nyou have a Bestial Minion",
                ],
            ),
            (
                "Poison",
                &[
                    "Projectiles from Attacks have #% chance to Poison on Hit while\nyou have a Bestial Minion",
                ],
            ),
            (
                "Bleeding",
                &[
                    "Projectiles from Attacks have #% chance to inflict Bleeding on Hit while\nyou have a Bestial Minion",
                ],
            ),
        ]),
        "Doryani's Invitation" => first(&[
            ("Physical", &["#% increased Global Physical Damage"]),
            ("Fire", &["#% increased Fire Damage"]),
            ("Cold", &["#% increased Cold Damage"]),
            ("Lightning", &["#% increased Lightning Damage"]),
        ]),
        "Impresence" => first(&[
            ("Cold", &["Adds # to # Cold Damage"]),
            ("Chaos", &["Adds # to # Chaos Damage"]),
            ("Fire", &["Adds # to # Fire Damage"]),
            ("Lightning", &["Adds # to # Lightning Damage"]),
            ("Physical", &["Adds # to # Physical Damage"]),
        ]),
        "Voices" => match roll_of(
            item,
            "Adds # Small Passive Skills which grant nothing",
            false,
        ) {
            Some(7.0) => Some("7 passives"),
            Some(5.0) => Some("5 passives"),
            Some(3.0) => Some("3 passives"),
            _ => None,
        },
        "The First Crest" => first(&[
            (
                "Experience",
                &[
                    "Aureus Coins are converted to Experience upon defeating the Herald of the Scourge",
                ],
            ),
            (
                "Relics",
                &["Aureus Coins are converted to Relics upon defeating the Herald of the Scourge"],
            ),
            (
                "Tainted Currency",
                &[
                    "Aureus Coins are converted to Tainted Currency upon defeating the Herald of the Scourge",
                ],
            ),
        ]),
        _ => None,
    }
}

/// `NAMESPACE_MAP` of `splitJsonBlob`: overview type → (namespace, url path).
const NAMESPACE_MAP: &[(&str, &str, &str)] = &[
    ("ITEM", "currency", "Currency"),
    ("ITEM", "fragments", "Fragment"),
    ("ITEM", "delirium-orbs", "DeliriumOrb"),
    ("ITEM", "artifacts", "Artifact"),
    ("ITEM", "base-types", "BaseType"),
    ("ITEM", "fossils", "Fossil"),
    ("ITEM", "resonators", "Resonator"),
    ("ITEM", "incubators", "Incubator"),
    ("ITEM", "oils", "Oil"),
    ("ITEM", "vials", "Vial"),
    ("ITEM", "invitations", "Invitation"),
    ("ITEM", "blighted-maps", "BlightedMap"),
    ("ITEM", "blight-ravaged-maps", "BlightRavagedMap"),
    ("ITEM", "essences", "Essence"),
    ("ITEM", "maps", "Map"),
    ("ITEM", "tattoos", "Tattoo"),
    ("ITEM", "omens", "Omen"),
    ("ITEM", "coffins", "Coffin"),
    ("ITEM", "allflame-embers", "AllflameEmber"),
    ("ITEM", "djinn-coins", "DjinnCoin"),
    ("ITEM", "astrolabes", "Astrolabe"),
    ("ITEM", "runegrafts", "Runegraft"),
    ("ITEM", "ducats", "Ducat"),
    ("ITEM", "enshrouding-crystals", "EnshroudingCrystal"),
    ("ITEM", "corpses", "Corpse"),
    ("ITEM", "threads", "Thread"),
    ("DIVINATION_CARD", "divination-cards", "DivinationCard"),
    ("CAPTURED_BEAST", "beasts", "Beast"),
    ("UNIQUE", "unique-jewels", "UniqueJewel"),
    ("UNIQUE", "unique-flasks", "UniqueFlask"),
    ("UNIQUE", "unique-weapons", "UniqueWeapon"),
    ("UNIQUE", "unique-armours", "UniqueArmour"),
    ("UNIQUE", "unique-accessories", "UniqueAccessory"),
    ("UNIQUE", "unique-maps", "UniqueMap"),
    ("UNIQUE", "unique-relics", "UniqueRelic"),
    ("UNIQUE", "unique-tinctures", "UniqueTincture"),
    ("GEM", "skill-gems", "SkillGem"),
];

#[derive(Deserialize)]
struct Dense {
    #[serde(default, rename = "currencyOverviews")]
    currency: Vec<Overview>,
    #[serde(default, rename = "itemOverviews")]
    items: Vec<Overview>,
}

#[derive(Deserialize)]
struct Overview {
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    lines: Vec<NinjaLine>,
}

/// `NinjaDenseInfo`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct NinjaLine {
    pub name: String,
    #[serde(default)]
    pub variant: Option<String>,
    pub chaos: f64,
    #[serde(default)]
    pub graph: Vec<Option<f64>>,
}

/// A reference price found for an item.
#[derive(Debug, Clone, PartialEq)]
pub struct PriceEntry {
    pub chaos: f64,
    /// Change in % over the last 7 days, oldest first.
    pub graph: Vec<Option<f64>>,
    /// The item's page on poe.ninja.
    pub url: String,
}

/// One price, kept small: tens of thousands are loaded.
#[derive(Debug, Clone, PartialEq)]
struct Compact {
    /// Index in [`NAMESPACE_MAP`], for the url.
    overview: u8,
    chaos: f64,
    graph: Box<[Option<f32>]>,
}

/// The prices of one league (`PRICES_DB`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PriceDb {
    league: String,
    /// The first overview listing an entry wins, as the scan of `findPriceByQuery`.
    entries: HashMap<DetailsId, Compact>,
}

impl PriceDb {
    /// Decodes `poe.ninja/poe1/api/economy/current/dense/overviews`.
    ///
    /// # Errors
    ///
    /// The answer is not the expected JSON.
    pub fn parse(league: &str, json: &str) -> Result<Self, serde_json::Error> {
        let dense: Dense = serde_json::from_str(json)?;
        let mut entries = HashMap::new();
        for overview in dense.currency.into_iter().chain(dense.items) {
            let Some(index) = NAMESPACE_MAP
                .iter()
                .position(|(_, _, t)| *t == overview.kind)
            else {
                continue;
            };
            let ns = NAMESPACE_MAP[index].0;
            for line in overview.lines {
                let id = DetailsId {
                    ns: ns.to_owned(),
                    name: line.name,
                    variant: line.variant,
                };
                #[allow(clippy::cast_possible_truncation, reason = "percent changes")]
                entries.entry(id).or_insert_with(|| Compact {
                    overview: u8::try_from(index).unwrap_or(u8::MAX),
                    chaos: line.chaos,
                    graph: line.graph.iter().map(|g| g.map(|v| v as f32)).collect(),
                });
            }
        }
        entries.shrink_to_fit();
        Ok(Self {
            league: league.to_owned(),
            entries,
        })
    }

    #[must_use]
    pub fn league(&self) -> &str {
        &self.league
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// `findPriceByQuery`.
    #[must_use]
    pub fn find(&self, id: &DetailsId) -> Option<PriceEntry> {
        let entry = self.entries.get(id)?;
        let url = NAMESPACE_MAP.get(usize::from(entry.overview))?.1;
        Some(PriceEntry {
            chaos: entry.chaos,
            graph: entry.graph.iter().map(|g| g.map(f64::from)).collect(),
            url: format!(
                "https://poe.ninja/poe1/economy/{}/{url}/{}",
                league_url_id(&self.league),
                details_path(id)
            ),
        })
    }

    /// `xchgRate`: the Divine Orb in chaos, when it looks sane.
    #[must_use]
    pub fn xchg_rate(&self) -> Option<f64> {
        let divine = self.find(&DetailsId {
            ns: "ITEM".into(),
            name: "Divine Orb".into(),
            variant: None,
        })?;
        (divine.chaos >= 30.0).then_some(divine.chaos)
    }
}

/// The overviews URL of a league.
#[must_use]
pub fn overviews_url(league: &str) -> String {
    format!(
        "https://poe.ninja/poe1/api/economy/current/dense/overviews?league={}&language=en",
        league.replace(' ', "%20")
    )
}

/// `selectedLeagueToUrl`.
#[must_use]
pub fn league_url_id(league: &str) -> String {
    match league {
        "Standard" => "standard".to_owned(),
        "Hardcore" => "hardcore".to_owned(),
        _ => {
            let mut id = league.replacen("Hardcore ", "", 1).to_lowercase();
            if league.starts_with("Hardcore ") {
                id.push_str("hc");
            }
            id
        }
    }
}

/// `denseInfoToDetailsId`.
fn details_path(id: &DetailsId) -> String {
    let text = match &id.variant {
        Some(v) => format!("{}, {v}", id.name),
        None => id.name.clone(),
    };
    // `normalize('NFKD')`: accents become separate marks, dropped with the other non-ASCII
    text.nfkd()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, ':' | '-' | ' '))
        .collect::<String>()
        .to_lowercase()
        .replace(' ', "-")
}

/// `CurrencyValue`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CurrencyValue {
    pub min: f64,
    pub max: f64,
    pub currency: Currency,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Currency {
    Chaos,
    Div,
}

impl Currency {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Chaos => "chaos",
            Self::Div => "div",
        }
    }
}

/// `autoCurrency` for one value: chaos, or divines above the rate.
#[must_use]
pub fn auto_currency(value: f64, rate: Option<f64>) -> CurrencyValue {
    let rate = rate.unwrap_or(9999.0);
    let one = |v: f64, currency| CurrencyValue {
        min: v,
        max: v,
        currency,
    };
    if value > rate * 0.94 {
        if value < rate * 1.06 {
            one(1.0, Currency::Div)
        } else {
            one(value / rate, Currency::Div)
        }
    } else {
        one(value, Currency::Chaos)
    }
}

/// `Number.prototype.toFixed`: rounds the exact value, a tie going away from zero (Rust's
/// formatting rounds ties to even).
#[must_use]
pub fn to_fixed(value: f64, dp: usize) -> String {
    if !value.is_finite() {
        return value.to_string();
    }
    // the exact decimal expansion of a double has at most 1074 fractional digits
    let exact = format!("{:.1074}", value.abs());
    let (int, frac) = exact.split_once('.').unwrap_or((&exact, ""));
    let mut digits: Vec<u8> = int.bytes().chain(frac.bytes().take(dp)).collect();
    let rest = frac.as_bytes().get(dp..).unwrap_or_default();
    if rest.first().is_some_and(|d| *d >= b'5') {
        // round up: propagate the carry
        let mut i = digits.len();
        loop {
            if i == 0 {
                digits.insert(0, b'1');
                break;
            }
            i -= 1;
            if digits[i] == b'9' {
                digits[i] = b'0';
            } else {
                digits[i] += 1;
                break;
            }
        }
    }
    let int_len = digits.len() - dp;
    let mut out = String::new();
    let zero = digits.iter().all(|d| *d == b'0');
    if value < 0.0 && !zero {
        out.push('-');
    }
    out.push_str(std::str::from_utf8(&digits[..int_len]).unwrap_or("0"));
    if dp > 0 {
        out.push('.');
        out.push_str(std::str::from_utf8(&digits[int_len..]).unwrap_or(""));
    }
    out
}

/// `Number(value.toFixed(dp))` printed back: no trailing zeros.
#[must_use]
pub fn js_number_fixed(value: f64, dp: usize) -> String {
    let s = to_fixed(value, dp);
    let s = if s.contains('.') {
        s.trim_end_matches('0').trim_end_matches('.')
    } else {
        &s
    };
    if s == "-0" {
        "0".to_owned()
    } else {
        s.to_owned()
    }
}

/// `displayRounding`: one decimal under 10 (spaced with hair spaces), integers above.
#[must_use]
pub fn display_rounding(value: f64, fraction: bool) -> String {
    if fraction && value.abs() < 1.0 {
        if value == 0.0 {
            return "0".to_owned();
        }
        let r = format!("1\u{200A}/\u{200A}{}", display_rounding(1.0 / value, false));
        return if r == "1\u{200A}/\u{200A}1" {
            "1".to_owned()
        } else {
            r
        };
    }
    if value.abs() < 10.0 {
        return js_number_fixed(value, 1).replace('.', "\u{200A}.\u{200A}");
    }
    // `Math.round`: half up, also for negatives
    format!("{:.0}", (value + 0.5).floor())
}

/// Which way the price goes (`forecast` of `deltaFromGraph`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Forecast {
    Up,
    Down,
    Const,
}

/// `deltaFromGraph`: the 7-day trend of a price.
#[derive(Debug, Clone, PartialEq)]
pub struct Trend {
    pub points: Vec<f64>,
    pub draw_min: f64,
    pub draw_max: f64,
    pub forecast: Forecast,
    /// Twice the standard deviation of the daily changes, e.g. `12 %`.
    pub text: String,
}

/// `deltaFromGraph`.
#[must_use]
pub fn delta_from_graph(graph: &[Option<f64>]) -> Option<Trend> {
    let points: Vec<f64> = graph.iter().flatten().copied().collect();
    if points.len() < 2 {
        return None;
    }
    let mut forecast = Forecast::Const;
    if points.len() == 7 {
        let positive = points.iter().filter(|p| **p > 0.0).count();
        let negative = points.iter().filter(|p| **p < 0.0).count();
        if positive >= 4 || points[4..].iter().all(|p| *p > 0.0) {
            forecast = Forecast::Up;
        } else if negative >= 4 || points[4..].iter().all(|p| *p < 0.0) {
            forecast = Forecast::Down;
        }
    }
    #[allow(clippy::cast_precision_loss, reason = "at most 7 points")]
    let n = points.len() as f64;
    let mean = points.iter().sum::<f64>() / n;
    let change = (points.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / (n - 1.0)).sqrt();
    let pad = if change == 0.0 { 1.0 } else { change };
    let draw_min = points.iter().copied().fold(f64::INFINITY, f64::min) - pad;
    let draw_max = points.iter().copied().fold(f64::NEG_INFINITY, f64::max) + pad;
    Some(Trend {
        text: format!("{:.0}\u{2009}%", (change * 2.0 + 0.5).floor()),
        points,
        draw_min,
        draw_max,
        forecast,
    })
}

/// `MarketRatio` of `TradeBulk.vue`: the poe.ninja price as an offer, currency per items.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MarketRatio {
    pub exchange_amount: f64,
    pub item_amount: f64,
}

impl MarketRatio {
    #[must_use]
    pub fn ratio(self) -> f64 {
        self.exchange_amount / self.item_amount
    }
}

/// `useMarketRatioFinder` for Chaos Orbs: `None` when the item is worth a divine or more.
#[must_use]
pub fn market_ratio_chaos(chaos: f64, rate: Option<f64>) -> Option<MarketRatio> {
    if chaos >= rate.unwrap_or(9999.0) * 1.06 {
        return None;
    }
    Some(if chaos > 4.0 {
        MarketRatio {
            exchange_amount: chaos,
            item_amount: 1.0,
        }
    } else {
        let price = if chaos > 1.0 { 20.0 } else { 10.0 };
        MarketRatio {
            exchange_amount: price,
            item_amount: price / chaos,
        }
    })
}

/// `useMarketRatioFinder` for Divine Orbs.
#[must_use]
pub fn market_ratio_divine(chaos: f64, rate: Option<f64>) -> Option<MarketRatio> {
    let rate = rate?;
    Some(if chaos > rate * 0.94 {
        MarketRatio {
            exchange_amount: chaos / rate,
            item_amount: 1.0,
        }
    } else {
        let price = if chaos > rate * 0.2 { 2.0 } else { 1.0 };
        MarketRatio {
            exchange_amount: price,
            item_amount: price * (rate / chaos),
        }
    })
}
