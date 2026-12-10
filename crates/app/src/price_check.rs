//! The checked item: parsing, presets, trade mode and the state of the search
//! (APT's `PriceCheckWindow.vue` item handling and `CheckedItem.vue`).

use crate::config::{CollapseListings, PriceCheckSettings};
use crate::edit::{Edit, EditState, Outcome};
use poe_parser::{ItemCategory, ItemRarity, ParsedItem};
use poe_trade::categories::category_trade_id;
use poe_trade::filters::{FilterPreset, PresetOptions, Presets, create_presets};
use poe_trade::query::bulk::BulkSearch;
use poe_trade::query::results::{GroupedResult, PricingResult, SearchResult, group_results};
use poe_trade::query::{TradeMode, api_to_satisfy_search};

/// An item that could not be checked (`UiErrorBox` with the raw text).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemError {
    /// `item.parse_error`, `item.unknown`…
    pub code: &'static str,
    pub raw_text: String,
}

impl ItemError {
    /// English title (`app_i18n.json`).
    #[must_use]
    pub fn title(&self) -> &'static str {
        match self.code {
            "item.unknown" => "Unknown Item",
            _ => "An error occurred while parsing the item",
        }
    }

    /// English help text (`<code>_help`).
    #[must_use]
    pub fn help(&self) -> &'static str {
        match self.code {
            "item.unknown" => {
                "If this Item was introduced in this League, it will likely be supported in the \
                 next app update."
            }
            _ => "This is probably a bug and you can report it on GitHub.",
        }
    }
}

/// Parses the clipboard like `PriceCheckWindow.vue` (non-unique sentinels are unknown).
///
/// # Errors
///
/// The item cannot be priced.
pub fn parse_item(clipboard: &str) -> Result<ParsedItem, ItemError> {
    let fail = |code| ItemError {
        code,
        raw_text: clipboard.to_owned(),
    };
    let item = poe_parser::parse_clipboard(clipboard).map_err(|e| fail(e.code()))?;
    if item.category == Some(ItemCategory::Sentinel) && item.rarity != Some(ItemRarity::Unique) {
        return Err(fail("item.unknown"));
    }
    Ok(item)
}

/// State of the trade search of the window.
#[derive(Debug, Clone, PartialEq)]
pub enum Search {
    /// Not started: the "Search" button is shown (`doSearch` false).
    Idle,
    /// Waiting for the search answer.
    Searching,
    /// Listings arriving, page by page.
    Results {
        result: SearchResult,
        listings: Vec<PricingResult>,
        /// More pages are being fetched.
        fetching: bool,
    },
    /// Bulk exchange offers, per currency.
    Bulk(BulkResults),
    /// `UiErrorBox` "Trade site request failed".
    Failed(String),
}

/// The currency offered for the item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Have {
    Chaos,
    Divine,
}

impl Have {
    #[must_use]
    pub fn tag(self) -> &'static str {
        match self {
            Self::Chaos => "chaos",
            Self::Divine => "divine",
        }
    }

    #[must_use]
    pub fn from_tag(tag: &str) -> Option<Self> {
        match tag {
            "chaos" => Some(Self::Chaos),
            "divine" => Some(Self::Divine),
            _ => None,
        }
    }
}

/// `TradeBulk.vue`'s `result`: offers per currency (`None`: not loaded yet) and the tab shown.
#[derive(Debug, Clone, PartialEq)]
pub struct BulkResults {
    pub chaos: Option<BulkSearch>,
    pub divine: Option<BulkSearch>,
    pub selected: Have,
    /// A currency is being loaded on demand.
    pub loading: bool,
}

impl BulkResults {
    /// The first answer, and the tab with the most offers (`watch(result)`).
    #[must_use]
    pub fn new(searches: Vec<Option<BulkSearch>>) -> Self {
        let mut results = Self {
            chaos: None,
            divine: None,
            selected: Have::Chaos,
            loading: false,
        };
        for search in searches.into_iter().flatten() {
            results.set(search);
        }
        results.selected = match (&results.divine, &results.chaos) {
            (Some(_), None) => Have::Divine,
            (Some(d), Some(c)) if d.total > c.total => Have::Divine,
            _ => Have::Chaos,
        };
        results
    }

    fn set(&mut self, search: BulkSearch) {
        match Have::from_tag(&search.have_tag) {
            Some(Have::Chaos) => self.chaos = Some(search),
            Some(Have::Divine) => self.divine = Some(search),
            None => {}
        }
    }

    #[must_use]
    pub fn get(&self, have: Have) -> Option<&BulkSearch> {
        match have {
            Have::Chaos => self.chaos.as_ref(),
            Have::Divine => self.divine.as_ref(),
        }
    }

    /// A currency loaded on demand: its exact total corrects the guess made for the other one.
    pub fn loaded(&mut self, search: BulkSearch) {
        let other = match Have::from_tag(&search.have_tag) {
            Some(Have::Chaos) => &mut self.divine,
            Some(Have::Divine) => &mut self.chaos,
            None => return,
        };
        if let Some(other) = other {
            other.total = other.total.saturating_sub(search.total);
        }
        self.loading = false;
        self.set(search);
    }
}

/// `CheckedItem.vue`.
#[derive(Debug, Clone)]
pub struct CheckedItem {
    pub item: ParsedItem,
    pub presets: Presets,
    pub trade_mode: TradeMode,
    pub league: String,
    pub search: Search,
    /// Whether the search starts at once.
    pub initial_search: bool,
    /// Fields being typed, hidden stats shown.
    pub edit: EditState,
    collapse_merchant: bool,
}

/// Why an item cannot be searched yet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NotReady {
    /// No league selected (APT shows nothing but the title bar).
    NoLeague,
    /// The filters code refused the item.
    Filters(&'static str),
}

impl CheckedItem {
    /// Builds the presets and decides the initial search, as `CheckedItem.vue`'s `watch(item)`.
    ///
    /// # Errors
    ///
    /// No league, or the filters code refused the item.
    pub fn new(
        item: ParsedItem,
        settings: &PriceCheckSettings,
        league: Option<&str>,
        locked: bool,
    ) -> Result<Self, NotReady> {
        let league = league.filter(|l| !l.is_empty()).ok_or(NotReady::NoLeague)?;
        let options = PresetOptions {
            league: league.to_owned(),
            // APT's widget never exposes these: the price check uses its defaults
            merchant_only: true,
            currency: settings.default_currency.clone(),
            collapse_listings: match settings.collapse_listings {
                CollapseListings::Api => poe_trade::filters::CollapseListings::Api,
                CollapseListings::App => poe_trade::filters::CollapseListings::App,
            },
            activate_stock_filter: settings.activate_stock_filter,
            use_en: false,
            search_stat_range: settings.search_stat_range,
        };
        let presets = create_presets(&item, &options).map_err(|e| NotReady::Filters(e.0))?;
        let active = presets
            .active()
            .ok_or(NotReady::Filters("no active preset"))?;
        let trade_mode = api_to_satisfy_search(&item, &active.stats, &active.filters);
        let wanted = if locked {
            settings.locked_initial_search
        } else {
            settings.smart_initial_search
        };
        let initial_search = wanted && smart_initial_search(&item, &presets);
        let collapse_merchant = active.filters.trade.collapse_merchant;
        Ok(Self {
            item,
            presets,
            trade_mode,
            league: league.to_owned(),
            search: Search::Idle,
            initial_search,
            edit: EditState::default(),
            collapse_merchant,
        })
    }

    /// A change of the player; the results are hidden when they no longer match the filters.
    pub fn apply_edit(&mut self, edit: Edit) -> Outcome {
        let outcome = crate::edit::apply(
            &mut self.presets.presets,
            &mut self.presets.active,
            &mut self.edit,
            edit,
        );
        if outcome != Outcome::None {
            let active = self.active();
            let mode = api_to_satisfy_search(&self.item, &active.stats, &active.filters);
            let collapse = active.filters.trade.collapse_merchant;
            self.trade_mode = mode;
            self.collapse_merchant = collapse;
        }
        if outcome == Outcome::Stale {
            // `doSearch = false`: the player presses Search again
            self.search = Search::Idle;
        }
        outcome
    }

    #[must_use]
    pub fn active(&self) -> &FilterPreset {
        self.presets.active().expect("checked at construction")
    }

    /// Listings merged like `TradeListing.vue`.
    #[must_use]
    pub fn grouped(&self) -> Vec<GroupedResult> {
        match &self.search {
            Search::Results { listings, .. } => group_results(listings, self.collapse_merchant),
            _ => Vec::new(),
        }
    }
}

/// The item kinds APT searches at once when `smartInitialSearch` is on.
fn smart_initial_search(item: &ParsedItem, presets: &Presets) -> bool {
    let category = item.category;
    item.rarity == Some(ItemRarity::Unique)
        || presets.active == "filters.preset_bulk"
        || item.map_completion_reward.is_some()
        || matches!(
            category,
            Some(
                ItemCategory::HeistContract
                    | ItemCategory::HeistBlueprint
                    | ItemCategory::SanctumRelic
                    | ItemCategory::Charm
                    | ItemCategory::Idol
            )
        )
        || item.info.ref_name == "Viscera"
        || (category.is_none_or(|c| category_trade_id(c).is_none())
            && item.info.ref_name != "Mercenary Warrant")
        || item.is_unidentified
        || item.is_veiled
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings() -> PriceCheckSettings {
        PriceCheckSettings {
            hotkey: Some("D".into()),
            hotkey_hold: "Ctrl".into(),
            hotkey_locked: Some("Ctrl + Alt + D".into()),
            smart_initial_search: true,
            locked_initial_search: true,
            search_stat_range: 10.0,
            collapse_listings: CollapseListings::Api,
            activate_stock_filter: false,
            api_latency_seconds: 2.0,
            show_cursor: true,
            default_currency: None,
        }
    }

    fn fixture(name: &str) -> String {
        let path = format!(
            "{}/../../tests/fixtures/items/{name}.txt",
            env!("CARGO_MANIFEST_DIR")
        );
        std::fs::read_to_string(path).expect("fixture")
    }

    #[test]
    fn uniques_search_at_once() {
        let item = parse_item(&fixture("ahn-s-contempt")).unwrap();
        let checked = CheckedItem::new(item, &settings(), Some("Standard"), false).unwrap();
        assert!(checked.initial_search);
        assert_eq!(checked.trade_mode, TradeMode::Trade);
        assert_eq!(checked.search, Search::Idle);
    }

    #[test]
    fn needs_a_league() {
        let item = parse_item(&fixture("ahn-s-contempt")).unwrap();
        let err = CheckedItem::new(item, &settings(), None, false).unwrap_err();
        assert_eq!(err, NotReady::NoLeague);
    }

    fn search(tag: &str, total: u64) -> BulkSearch {
        BulkSearch {
            query_id: "Q".into(),
            have_tag: tag.into(),
            total,
            listed: Vec::new(),
        }
    }

    #[test]
    fn bulk_shows_the_currency_with_most_offers() {
        let r = BulkResults::new(vec![Some(search("divine", 30)), Some(search("chaos", 12))]);
        assert_eq!(r.selected, Have::Divine);
        let r = BulkResults::new(vec![Some(search("divine", 30)), None]);
        assert_eq!(r.selected, Have::Divine);
        let mut r = BulkResults::new(vec![Some(search("divine", 3)), Some(search("chaos", 12))]);
        assert_eq!(r.selected, Have::Chaos);
        // loading chaos on demand fixes the divine guess
        r.chaos = None;
        r.loaded(search("chaos", 2));
        assert_eq!(r.divine.as_ref().unwrap().total, 1);
    }

    #[test]
    fn bulk_items_search_at_once() {
        let item = parse_item(&fixture("abrasive-catalyst")).unwrap();
        let checked = CheckedItem::new(item, &settings(), Some("Standard"), false).unwrap();
        assert_eq!(checked.trade_mode, TradeMode::Bulk);
        assert!(checked.initial_search);
    }

    #[test]
    fn garbage_is_a_parse_error() {
        let err = parse_item("hello").unwrap_err();
        assert_eq!(err.code, "item.parse_error");
        assert_eq!(err.raw_text, "hello");
    }
}
