//! Editing the filters of a checked item (US3): stale results, regenerated request, trade link.

use poe_trade::client::TradeClient;
use poe_trade::filters::FilterOrGroup;
use poe_trade::query::trade::create_trade_request;
use rust_poe_trade::config::{CollapseListings, PriceCheckSettings};
use rust_poe_trade::edit::{Bound, Edit, ItemFilter, Outcome, StatPath};
use rust_poe_trade::price_check::{CheckedItem, Search, parse_item};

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

fn rare() -> CheckedItem {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/fixtures/items/armageddon-palm.txt"
    );
    let item = parse_item(&std::fs::read_to_string(path).expect("fixture")).expect("parses");
    CheckedItem::new(item, &settings(), Some("Standard"), true).expect("checkable")
}

/// The first stat of the preset that has a roll.
fn rolled(checked: &CheckedItem) -> StatPath {
    let index = checked
        .active()
        .stats
        .iter()
        .position(|s| matches!(s, FilterOrGroup::Filter(f) if f.roll.is_some()))
        .expect("a stat with a roll");
    StatPath {
        index,
        member: None,
    }
}

fn query(checked: &CheckedItem) -> serde_json::Value {
    let preset = checked.active();
    create_trade_request(&preset.filters, &preset.stats).expect("request")
}

#[test]
fn editing_a_stat_hides_the_results_and_changes_the_request() {
    let mut checked = rare();
    checked.search = Search::Searching;
    let before = query(&checked);
    let path = rolled(&checked);

    assert_eq!(
        checked.apply_edit(Edit::StatBound(path, Bound::Min, "12".into())),
        Outcome::Stale
    );
    assert_eq!(checked.search, Search::Idle);
    let after = query(&checked);
    assert_ne!(before, after);
    assert!(after.to_string().contains("\"min\":12"), "{after}");

    // typing a sign alone keeps the value
    assert_eq!(
        checked.apply_edit(Edit::StatBound(path, Bound::Min, "-".into())),
        Outcome::None
    );
    assert_eq!(query(&checked), after);
}

#[test]
fn toggling_filters_changes_the_request() {
    let mut checked = rare();
    let before = query(&checked);
    let path = rolled(&checked);
    assert_eq!(checked.apply_edit(Edit::ToggleStat(path)), Outcome::Stale);
    assert_ne!(query(&checked), before);
    assert_eq!(checked.apply_edit(Edit::ToggleStat(path)), Outcome::Stale);
    assert_eq!(query(&checked), before);

    let ilvl = checked
        .active()
        .filters
        .item_level
        .clone()
        .expect("item level");
    assert_eq!(
        checked.apply_edit(Edit::ItemBound(
            ItemFilter::ItemLevel,
            Bound::Min,
            "84".into()
        )),
        Outcome::Stale
    );
    let after = checked
        .active()
        .filters
        .item_level
        .clone()
        .expect("item level");
    assert_eq!(after.value, 84.0);
    assert!(!after.disabled);
    assert_ne!(after, ilvl);
    // an empty minimum disables the filter
    checked.apply_edit(Edit::ItemBound(
        ItemFilter::ItemLevel,
        Bound::Min,
        String::new(),
    ));
    assert!(
        checked
            .active()
            .filters
            .item_level
            .as_ref()
            .expect("item level")
            .disabled
    );
}

#[test]
fn trade_filters_search_again() {
    let mut checked = rare();
    assert_eq!(checked.apply_edit(Edit::Offline(true)), Outcome::Research);
    assert_eq!(checked.apply_edit(Edit::Offline(true)), Outcome::None);
    assert!(query(&checked).to_string().contains("\"any\""));
    assert_eq!(
        checked.apply_edit(Edit::Listed(Some("1day".into()))),
        Outcome::Research
    );
}

#[test]
fn presets_switch() {
    let mut checked = rare();
    let ids: Vec<String> = checked
        .presets
        .presets
        .iter()
        .map(|p| p.id.clone())
        .collect();
    let other = ids
        .iter()
        .find(|id| **id != checked.presets.active)
        .cloned();
    if let Some(other) = other {
        assert_eq!(
            checked.apply_edit(Edit::Preset(other.clone())),
            Outcome::Stale
        );
        assert_eq!(checked.presets.active, other);
    }
    let same = checked.presets.active.clone();
    assert_eq!(checked.apply_edit(Edit::Preset(same)), Outcome::None);
}

#[test]
fn the_trade_link_carries_the_request() {
    let checked = rare();
    let client = TradeClient::new(0.0);
    let link = client.search_link(&checked.league, &query(&checked));
    assert!(link.starts_with("https://www.pathofexile.com/trade/search/Standard?q=%7B"));
    let encoded = link.split("?q=").nth(1).expect("query");
    let decoded = percent_decode(encoded);
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&decoded).expect("json"),
        query(&checked)
    );
}

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            out.push(u8::from_str_radix(&s[i + 1..i + 3], 16).expect("hex"));
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).expect("utf-8")
}

#[test]
fn an_option_selects_then_toggles_the_stat() {
    let mut checked = rare();
    let index = checked
        .active()
        .stats
        .iter()
        .position(|s| matches!(s, FilterOrGroup::Filter(f) if f.option.is_some()))
        .expect("the empty modifier stat");
    let path = StatPath {
        index,
        member: None,
    };
    let stat = |c: &CheckedItem| match &c.active().stats[index] {
        FilterOrGroup::Filter(f) => (f.option.as_ref().map(|o| o.value), f.disabled),
        FilterOrGroup::Group(_) => unreachable!(),
    };
    let (before, _) = stat(&checked);
    let other = if before == Some(2.0) { 1.0 } else { 2.0 };

    // another option: selected and enabled
    assert_eq!(
        checked.apply_edit(Edit::StatOption(path, other)),
        Outcome::Stale
    );
    assert_eq!(stat(&checked), (Some(other), false));
    // the same option again: the stat toggles
    checked.apply_edit(Edit::StatOption(path, other));
    assert_eq!(stat(&checked), (Some(other), true));
}
