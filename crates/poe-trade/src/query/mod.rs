//! Trade site requests (`renderer/src/web/price-check/trade/`).

pub mod bulk;
pub mod json;
pub mod results;
pub mod trade;

use crate::filters::{FilterOrGroup, ItemFilters};
use poe_parser::ParsedItem;

/// Which trade API answers the search: the item search or the bulk exchange.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TradeMode {
    Trade,
    Bulk,
}

impl TradeMode {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Trade => "trade",
            Self::Bulk => "bulk",
        }
    }
}

/// `tradeTag`.
#[must_use]
pub fn trade_tag(item: &ParsedItem) -> Option<&str> {
    item.info.trade_tag.as_deref()
}

/// `apiToSatisfySearch`.
#[must_use]
pub fn api_to_satisfy_search(
    item: &ParsedItem,
    stats: &[FilterOrGroup],
    _filters: &ItemFilters,
) -> TradeMode {
    if stats.iter().any(FilterOrGroup::is_enabled) {
        return TradeMode::Trade;
    }
    if trade_tag(item).is_some() {
        TradeMode::Bulk
    } else {
        TradeMode::Trade
    }
}
