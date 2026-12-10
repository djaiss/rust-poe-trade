//! Search and fetch responses of the trade site, port of `requestTradeResultList`,
//! `requestResults` (`pathofexile-trade.ts`) and of the listing grouping of `TradeListing.vue`.

use serde::Deserialize;

/// `SearchResult`: answer of `POST /api/trade/search/{league}`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct SearchResult {
    pub id: String,
    pub result: Vec<String>,
    pub total: u64,
    #[serde(default)]
    pub inexact: bool,
}

/// `FetchResult`: one listing of `GET /api/trade/fetch/{ids}`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct FetchResult {
    pub id: String,
    #[serde(default)]
    pub item: FetchItem,
    #[serde(default)]
    pub listing: Listing,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct FetchItem {
    pub ilvl: Option<f64>,
    pub stack_size: Option<f64>,
    pub corrupted: Option<bool>,
    pub properties: Option<Vec<Property>>,
    pub note: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Property {
    /// `[text, display style]` pairs.
    pub values: Vec<(String, serde_json::Value)>,
    #[serde(rename = "type")]
    pub kind: Option<u32>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Listing {
    pub indexed: String,
    pub price: Option<Price>,
    pub fee: Option<f64>,
    pub account: Account,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Price {
    pub amount: f64,
    pub currency: String,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Account {
    pub name: String,
    pub last_character_name: String,
    pub online: Option<Online>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Online {
    pub status: Option<String>,
}

/// `PricingResult['accountStatus']`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountStatus {
    Offline,
    Online,
    Afk,
}

/// `PricingResult`: a listing as the price check window shows it.
#[derive(Debug, Clone, PartialEq)]
#[allow(clippy::struct_excessive_bools, reason = "mirrors APT's PricingResult")]
pub struct PricingResult {
    pub id: String,
    pub item_level: Option<String>,
    pub stack_size: Option<f64>,
    pub corrupted: Option<bool>,
    pub quality: Option<String>,
    pub level: Option<String>,
    pub stored_experience: Option<String>,
    pub relative_date: String,
    pub price_amount: f64,
    pub price_currency: String,
    pub is_mine: bool,
    pub has_note: bool,
    pub has_fee: bool,
    pub account_name: String,
    pub account_status: AccountStatus,
    pub ign: String,
}

// Property types of the fetch API.
const PROP_CORPSE_LEVEL: u32 = 78;
const PROP_STORED_EXPERIENCE: u32 = 31;
const PROP_QUALITY: u32 = 6;
const PROP_LEVEL: u32 = 5;

fn prop(item: &FetchItem, kind: u32) -> Option<String> {
    item.properties
        .as_ref()?
        .iter()
        .find(|p| p.kind == Some(kind))
        .and_then(|p| p.values.first())
        .map(|(v, _)| v.clone())
}

/// `String(number)` for the item level (`String(undefined)` when missing).
fn js_string(n: Option<f64>) -> String {
    match n {
        None => "undefined".to_owned(),
        Some(n) if n.fract() == 0.0 && n.abs() < 1e21 => format!("{n:.0}"),
        Some(n) => n.to_string(),
    }
}

/// The mapping of `requestResults`; `now` is the current Unix time in seconds.
#[must_use]
pub fn to_pricing_result(result: &FetchResult, account_name: &str, now: i64) -> PricingResult {
    let item = &result.item;
    let listing = &result.listing;
    let stored_experience = prop(item, PROP_STORED_EXPERIENCE)
        .filter(|s| !s.is_empty())
        .map(|s| {
            let digits: String = s.chars().filter(char::is_ascii_digit).collect();
            let n = digits.parse::<f64>().unwrap_or(0.0);
            js_string(Some((n / 1_000_000.0).floor()))
        });
    PricingResult {
        id: result.id.clone(),
        item_level: Some(prop(item, PROP_CORPSE_LEVEL).unwrap_or_else(|| js_string(item.ilvl))),
        stack_size: item.stack_size,
        corrupted: item.corrupted,
        quality: prop(item, PROP_QUALITY),
        level: prop(item, PROP_LEVEL),
        stored_experience,
        relative_date: parse_iso8601(&listing.indexed)
            .map(|t| relative_date(t, now))
            .unwrap_or_default(),
        price_amount: listing.price.as_ref().map_or(0.0, |p| p.amount),
        price_currency: listing
            .price
            .as_ref()
            .map_or_else(|| "no price".to_owned(), |p| p.currency.clone()),
        has_note: item.note.is_some(),
        has_fee: listing.fee.is_some(),
        is_mine: listing.account.name == account_name,
        ign: listing.account.last_character_name.clone(),
        account_name: listing.account.name.clone(),
        account_status: if listing.fee.is_some() {
            AccountStatus::Online
        } else {
            match &listing.account.online {
                Some(o) if o.status.as_deref() == Some("afk") => AccountStatus::Afk,
                Some(_) => AccountStatus::Online,
                None => AccountStatus::Offline,
            }
        },
    }
}

/// A listing with the number of times the same seller listed it.
#[derive(Debug, Clone, PartialEq)]
pub struct GroupedResult {
    pub result: PricingResult,
    pub listed_times: u32,
}

/// `groupedResults` of `TradeListing.vue`: merges consecutive listings of one seller.
#[must_use]
pub fn group_results(results: &[PricingResult], collapse_merchant: bool) -> Vec<GroupedResult> {
    let mut out: Vec<GroupedResult> = Vec::new();
    for result in results {
        if out.is_empty() || (result.has_fee && !collapse_merchant) {
            out.push(GroupedResult {
                result: result.clone(),
                listed_times: 1,
            });
            continue;
        }
        let len = out.len();
        #[allow(clippy::float_cmp, reason = "APT compares prices exactly")]
        let existing = out.iter_mut().enumerate().find(|(idx, added)| {
            let a = &added.result;
            (a.account_name == result.account_name
                && a.price_currency == result.price_currency
                && a.price_amount == result.price_amount)
                || (a.account_name == result.account_name && len - idx <= 2) // last or prev
        });
        if let Some((_, existing)) = existing {
            if let Some(stack) = existing
                .result
                .stack_size
                .filter(|s| poe_parser::js::truthy(*s))
            {
                existing.result.stack_size = Some(stack + result.stack_size.unwrap_or(f64::NAN));
            } else {
                existing.listed_times += 1;
            }
        } else {
            out.push(GroupedResult {
                result: result.clone(),
                listed_times: 1,
            });
        }
    }
    out
}

/// Results shown at once.
pub const SHOW_RESULTS: usize = 20;
/// The trade site fetches at most this many results of a search.
pub const API_FETCH_LIMIT: usize = 100;
const MIN_NOT_GROUPED: usize = 7;
const MIN_GROUPED: usize = 10;
/// Listings asked per fetch request.
pub const FETCH_PAGE: usize = 10;

/// `fetchMore`'s condition: whether to fetch the next page of results.
#[must_use]
pub fn should_fetch_more(grouped: &[GroupedResult], fetched: usize, total_ids: usize) -> bool {
    let total_grouped = grouped.len();
    let total_not_grouped = grouped.iter().filter(|g| g.listed_times <= 2).count();
    (total_not_grouped < MIN_NOT_GROUPED || total_grouped < MIN_GROUPED)
        && fetched < total_ids
        && fetched < API_FETCH_LIMIT
}

/// Unix time of an ISO 8601 UTC timestamp (`2024-05-01T12:34:56Z`), as the trade site sends.
#[must_use]
pub fn parse_iso8601(text: &str) -> Option<i64> {
    let (date, time) = text.split_once('T')?;
    let mut date = date.split('-').map(str::parse::<i64>);
    let year = date.next()?.ok()?;
    let month = date.next()?.ok()?;
    let day = date.next()?.ok()?;
    let time = time.trim_end_matches('Z').split(['+', '.']).next()?;
    let mut time = time.split(':').map(str::parse::<i64>);
    let hours = time.next()?.ok()?;
    let minutes = time.next()?.ok()?;
    let seconds = time.next().unwrap_or(Ok(0)).ok()?;
    Some(days_from_civil(year, month, day) * 86_400 + hours * 3_600 + minutes * 60 + seconds)
}

/// Days since 1970-01-01 of a proleptic Gregorian date (Howard Hinnant's algorithm).
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Luxon's `toRelative({ style: 'short' })` in English: the largest unit that counts at least
/// one, truncated. Months, quarters and years use their average length.
#[must_use]
pub fn relative_date(then: i64, now: i64) -> String {
    const UNITS: &[(f64, &str, &str)] = &[
        (31_556_952.0, "yr.", "yr."),
        (7_889_238.0, "qtr.", "qtrs."),
        (2_629_746.0, "mo.", "mo."),
        (604_800.0, "wk.", "wk."),
        (86_400.0, "day", "days"),
        (3_600.0, "hr.", "hr."),
        (60.0, "min.", "min."),
        (1.0, "sec.", "sec."),
    ];
    #[allow(clippy::cast_precision_loss, reason = "seconds since a listing")]
    let diff = (then - now) as f64;
    let (count, one, many) = UNITS
        .iter()
        .find(|(secs, _, _)| (diff / secs).abs() >= 1.0)
        .map_or((0.0, "sec.", "sec."), |(secs, one, many)| {
            ((diff / secs).trunc(), *one, *many)
        });
    let n = count.abs();
    #[allow(clippy::float_cmp, reason = "a whole count")]
    let unit = if n == 1.0 { one } else { many };
    if count < 0.0 {
        format!("{n} {unit} ago")
    } else {
        format!("in {n} {unit}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn result(account: &str, amount: f64, fee: bool) -> PricingResult {
        PricingResult {
            id: String::new(),
            item_level: None,
            stack_size: None,
            corrupted: None,
            quality: None,
            level: None,
            stored_experience: None,
            relative_date: String::new(),
            price_amount: amount,
            price_currency: "chaos".to_owned(),
            is_mine: false,
            has_note: false,
            has_fee: fee,
            account_name: account.to_owned(),
            account_status: AccountStatus::Online,
            ign: String::new(),
        }
    }

    #[test]
    fn decodes_listings_with_missing_fields() {
        // some accounts have no `lastCharacterName`; property values carry a style number
        let json = r#"{ "id": "x", "item": { "properties": [{ "values": [["+20%", 1]], "type": 6 }] },
            "listing": { "indexed": "2026-01-01T00:00:00Z", "account": { "name": "a" } } }"#;
        let r: FetchResult = serde_json::from_str(json).expect("lenient");
        let p = to_pricing_result(&r, "b", 0);
        assert_eq!(p.ign, "");
        assert_eq!(p.quality.as_deref(), Some("+20%"));
        assert_eq!(p.price_currency, "no price");
    }

    #[test]
    fn groups_like_trade_listing() {
        let r = [
            result("a", 1.0, false),
            result("a", 1.0, false),
            result("b", 2.0, false),
            result("a", 3.0, false), // "a" is the previous-but-one group: merged
            result("c", 4.0, true),  // merchant listing: kept apart
        ];
        let g = group_results(&r, false);
        assert_eq!(g.len(), 3);
        assert_eq!(g[0].listed_times, 3);
        assert_eq!(g[2].result.account_name, "c");
    }

    #[test]
    fn short_relative_dates() {
        let now = parse_iso8601("2026-12-10T12:00:00Z").expect("valid date");
        assert_eq!(relative_date(now - 30, now), "30 sec. ago");
        assert_eq!(relative_date(now - 5 * 60, now), "5 min. ago");
        assert_eq!(relative_date(now - 3_600, now), "1 hr. ago");
        assert_eq!(relative_date(now - 3 * 86_400, now), "3 days ago");
        assert_eq!(relative_date(now, now), "in 0 sec.");
    }

    #[test]
    fn parses_trade_timestamps() {
        assert_eq!(parse_iso8601("1970-01-02T00:00:01Z"), Some(86_401));
        assert_eq!(parse_iso8601("2026-12-10T12:00:00Z"), Some(1_796_904_000));
    }
}
