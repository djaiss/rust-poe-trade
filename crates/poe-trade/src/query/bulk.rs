//! Bulk exchange, port of `renderer/src/web/price-check/trade/pathofexile-bulk.ts`.
//!
//! The exchange API answers with the offers themselves: no second `fetch` request.

use super::json::num;
use super::results::{AccountStatus, parse_iso8601, relative_date};
use super::trade_tag;
use crate::filters::ItemFilters;
use poe_parser::ParsedItem;
use serde::Deserialize;
use serde_json::{Map, Value, json};

/// `SHOW_RESULTS` and `API_FETCH_LIMIT` of `pathofexile-bulk.ts`.
const SHOW_RESULTS: usize = 20;
const API_FETCH_LIMIT: u64 = 100;

/// The currencies offered in exchange (`have` of `TradeBulk.vue`): Chaos and Divine Orbs are not
/// priced in themselves, because many players set a wrong ratio at league start.
#[must_use]
pub fn have_for(item: &ParsedItem) -> Vec<&'static str> {
    match item.info.ref_name.as_str() {
        "Chaos Orb" => vec!["divine"],
        "Divine Orb" => vec!["chaos"],
        _ => vec!["divine", "chaos"],
    }
}

/// `createTradeRequest` of the bulk API: the body of `POST /api/trade/exchange/{league}`.
#[must_use]
pub fn create_bulk_request(filters: &ItemFilters, item: &ParsedItem, have: &[&str]) -> Value {
    let status = if filters.trade.offline {
        "any"
    } else if filters.trade.online_in_league {
        "onlineleague"
    } else {
        "online"
    };
    let mut query = Map::new();
    query.insert("have".into(), json!(have));
    query.insert("want".into(), json!([trade_tag(item)]));
    query.insert("status".into(), json!({ "option": status }));
    if let Some(stack) = filters.stack_size.as_ref().filter(|s| !s.disabled) {
        query.insert("minimum".into(), num(stack.value));
    }
    json!({ "engine": "new", "query": query, "sort": { "have": "asc" } })
}

/// `SearchResult` of the exchange API.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct ExchangeResult {
    pub id: String,
    /// Listings in the order of the answer (`preserve_order`): ties of the sort keep it, as in
    /// APT.
    #[serde(default, deserialize_with = "listings_in_order")]
    pub result: Vec<ExchangeListing>,
    #[serde(default)]
    pub total: u64,
}

fn listings_in_order<'de, D: serde::Deserializer<'de>>(
    de: D,
) -> Result<Vec<ExchangeListing>, D::Error> {
    let map = Map::<String, Value>::deserialize(de)?;
    map.into_iter()
        .map(|(_, v)| serde_json::from_value(v).map_err(serde::de::Error::custom))
        .collect()
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct ExchangeListing {
    pub id: String,
    pub listing: ExchangeListingInfo,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct ExchangeListingInfo {
    pub indexed: String,
    pub offers: Vec<Offer>,
    pub account: super::results::Account,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Offer {
    pub exchange: OfferExchange,
    pub item: OfferItem,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct OfferExchange {
    pub currency: String,
    pub amount: f64,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct OfferItem {
    pub amount: f64,
    pub stock: f64,
}

/// `PricingResult` of the bulk API: one offer.
#[derive(Debug, Clone, PartialEq)]
pub struct BulkOffer {
    pub id: String,
    pub relative_date: String,
    /// Currency given (`exchange.amount`) for `item_amount` items.
    pub exchange_amount: f64,
    pub item_amount: f64,
    pub stock: f64,
    pub account_status: AccountStatus,
    pub is_mine: bool,
    pub account_name: String,
    pub ign: String,
}

impl BulkOffer {
    /// Currency per item.
    #[must_use]
    pub fn ratio(&self) -> f64 {
        self.exchange_amount / self.item_amount
    }

    /// Trades the seller can fulfil (`Math.floor(stock / itemAmount)`).
    #[must_use]
    pub fn fulfill(&self) -> f64 {
        (self.stock / self.item_amount).floor()
    }
}

/// `BulkSearch`: the offers for one `have` currency.
#[derive(Debug, Clone, PartialEq)]
pub struct BulkSearch {
    pub query_id: String,
    pub have_tag: String,
    pub total: u64,
    pub listed: Vec<BulkOffer>,
}

fn to_offer(result: &ExchangeListing, account_name: &str, now: i64) -> BulkOffer {
    let listing = &result.listing;
    let offer = &listing.offers[0];
    let account = &listing.account;
    BulkOffer {
        id: result.id.clone(),
        relative_date: parse_iso8601(&listing.indexed)
            .map(|t| relative_date(t, now))
            .unwrap_or_default(),
        exchange_amount: offer.exchange.amount,
        item_amount: offer.item.amount,
        stock: offer.item.stock,
        is_mine: account.name == account_name,
        ign: account.last_character_name.clone(),
        account_name: account.name.clone(),
        account_status: match &account.online {
            Some(o) if o.status.as_deref() == Some("afk") => AccountStatus::Afk,
            Some(_) => AccountStatus::Online,
            None => AccountStatus::Offline,
        },
    }
}

/// The part of `execBulkSearch` after the request: offers split by `have` currency. `None` for
/// Chaos when its offers did not fit in the first answer (`loadedOnDemand`): ask again with
/// `have = ["chaos"]`.
#[must_use]
pub fn split_by_have(
    query: &ExchangeResult,
    have: &[&str],
    account_name: &str,
    now: i64,
) -> Vec<Option<BulkSearch>> {
    // listings in the API order (object keys keep insertion order in JS)
    let results: Vec<&ExchangeListing> = query
        .result
        .iter()
        .filter(|r| r.listing.offers.len() == 1)
        .collect();
    have.iter()
        .map(|&tag| {
            let mut tagged: Vec<&ExchangeListing> = results
                .iter()
                .copied()
                .filter(|r| r.listing.offers[0].exchange.currency == tag)
                .collect();
            let loaded_on_demand =
                tag == "chaos" && tagged.len() < SHOW_RESULTS && query.total > API_FETCH_LIMIT;
            if loaded_on_demand {
                return None;
            }
            let ratio = |r: &ExchangeListing| {
                r.listing.offers[0].exchange.amount / r.listing.offers[0].item.amount
            };
            tagged.sort_by(|a, b| ratio(a).total_cmp(&ratio(b)));
            let others = results.len() - tagged.len();
            let chaos_is_loaded = tag == "divine"
                && tagged.len() < results.len()
                && (others >= SHOW_RESULTS || query.total <= API_FETCH_LIMIT);
            let total = if chaos_is_loaded {
                tagged.len() as u64
            } else {
                // a best guess when the request had several `have` currencies
                query.total.saturating_sub(others as u64)
            };
            Some(BulkSearch {
                query_id: query.id.clone(),
                have_tag: tag.to_owned(),
                total,
                listed: tagged
                    .iter()
                    .take(SHOW_RESULTS)
                    .map(|r| to_offer(r, account_name, now))
                    .collect(),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn listing(id: &str, currency: &str, amount: f64, items: f64) -> Value {
        json!({ "id": id, "listing": {
            "indexed": "2026-12-10T11:00:00Z",
            "offers": [{ "exchange": { "currency": currency, "amount": amount },
                         "item": { "amount": items, "stock": 50 } }],
            "account": { "name": "seller", "online": {} }
        }})
    }

    #[test]
    fn splits_offers_by_currency_and_sorts_by_ratio() {
        let answer = r#"{ "id": "Q", "total": 4, "result": {
            "z": LZ, "a": LA, "b": LB, "c": LC } }"#
            .replace("LZ", &listing("z", "chaos", 6.0, 2.0).to_string())
            .replace("LA", &listing("a", "chaos", 3.0, 1.0).to_string())
            .replace("LB", &listing("b", "chaos", 10.0, 2.0).to_string())
            .replace("LC", &listing("c", "divine", 1.0, 40.0).to_string());
        let query: ExchangeResult = serde_json::from_str(&answer).unwrap();
        let now = parse_iso8601("2026-12-10T12:00:00Z").unwrap();
        let split = split_by_have(&query, &["divine", "chaos"], "me", now);
        let divine = split[0].as_ref().unwrap();
        let chaos = split[1].as_ref().unwrap();
        // few results: divine counts its own offers only
        assert_eq!(divine.total, 1);
        assert_eq!(chaos.total, 3);
        // same ratio: the order of the answer is kept ("z" before "a")
        assert_eq!(chaos.listed[0].id, "z");
        assert_eq!(chaos.listed[1].id, "a");
        assert_eq!(chaos.listed[2].ratio(), 5.0);
        assert_eq!(chaos.listed[1].fulfill(), 50.0);
        assert_eq!(chaos.listed[0].relative_date, "1 hr. ago");
    }

    #[test]
    fn chaos_loads_on_demand_when_the_answer_is_full_of_divine_offers() {
        let mut result = Map::new();
        for i in 0..20 {
            result.insert(
                format!("d{i}"),
                listing(&format!("d{i}"), "divine", 1.0, 100.0),
            );
        }
        let query: ExchangeResult =
            serde_json::from_value(json!({ "id": "Q", "total": 500, "result": result })).unwrap();
        let split = split_by_have(&query, &["divine", "chaos"], "me", 0);
        assert!(split[1].is_none());
        assert_eq!(split[0].as_ref().unwrap().total, 500);
    }
}
