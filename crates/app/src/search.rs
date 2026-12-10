//! The search of `TradeListing.vue`'s `useTradeApi().search`: one search, the first two pages of
//! listings, then more pages while too few distinct sellers are shown (`fetchMore`).

use poe_trade::client::{Clock, TradeClient, Transport};
use poe_trade::query::results::{
    FETCH_PAGE, PricingResult, SHOW_RESULTS, SearchResult, group_results, should_fetch_more,
};
use serde_json::Value;

/// Progress of a search.
#[derive(Debug, Clone, PartialEq)]
pub enum SearchEvent {
    /// The search answered: total and listing ids.
    Found(SearchResult),
    /// A page of listings.
    Page(Vec<PricingResult>),
    /// No more pages will be fetched.
    Done,
    Failed(String),
}

/// Runs the search, calling `emit` at each step; stops early when `emit` returns `false` (the
/// window closed or another search replaced this one).
pub fn run<T: Transport, C: Clock>(
    client: &TradeClient<T, C>,
    body: &Value,
    league: &str,
    account_name: &str,
    collapse_merchant: bool,
    mut emit: impl FnMut(SearchEvent) -> bool,
) {
    let result = match client.search(body, league) {
        Ok(result) => result,
        Err(e) => {
            emit(SearchEvent::Failed(e.to_string()));
            return;
        }
    };
    let ids = result.result.clone();
    if !emit(SearchEvent::Found(result.clone())) {
        return;
    }

    let mut listings: Vec<PricingResult> = Vec::new();
    let mut fetched = 0;
    // the first two pages, then more while `fetchMore` asks for it
    while fetched < ids.len()
        && (fetched < SHOW_RESULTS
            || should_fetch_more(
                &group_results(&listings, collapse_merchant),
                fetched,
                ids.len(),
            ))
    {
        let page = &ids[fetched..(fetched + FETCH_PAGE).min(ids.len())];
        match client.fetch(&result.id, page, account_name) {
            Ok(page) => {
                listings.extend(page.iter().cloned());
                if !emit(SearchEvent::Page(page)) {
                    return;
                }
            }
            Err(e) => {
                emit(SearchEvent::Failed(e.to_string()));
                return;
            }
        }
        fetched += FETCH_PAGE;
    }
    emit(SearchEvent::Done);
}
