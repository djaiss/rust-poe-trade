//! poe.ninja prices and trade leagues, from recorded answers (`tests/fixtures/api/`).

use poe_trade::leagues::{ApiLeague, League, is_popular, is_private_league, select, trade_leagues};
use poe_trade::prices::{
    Currency, DetailsId, Forecast, PriceDb, auto_currency, delta_from_graph, display_rounding,
    league_url_id, market_ratio_chaos, market_ratio_divine, overviews_url, to_fixed,
};

fn fixture(name: &str) -> String {
    let path = format!(
        "{}/../../tests/fixtures/api/{name}",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read_to_string(path).expect("fixture")
}

fn id(ns: &str, name: &str, variant: Option<&str>) -> DetailsId {
    DetailsId {
        ns: ns.into(),
        name: name.into(),
        variant: variant.map(Into::into),
    }
}

#[test]
fn finds_prices_and_the_divine_rate() {
    let db = PriceDb::parse("Hardcore Covens", &fixture("ninja-dense.json")).expect("decodes");
    let rate = db.xchg_rate().expect("divine price");
    assert!((30.0..10_000.0).contains(&rate));

    let catalyst = db
        .find(&id("ITEM", "Abrasive Catalyst", None))
        .expect("listed");
    assert!(catalyst.chaos > 0.0);
    assert_eq!(catalyst.graph.len(), 7);
    assert_eq!(
        catalyst.url,
        "https://poe.ninja/poe1/economy/covenshc/currency/abrasive-catalyst"
    );

    let unique = db
        .find(&id("UNIQUE", "Stasis Prison", Some("Carnal Armour, 6L")))
        .expect("listed");
    assert_eq!(
        unique.url,
        "https://poe.ninja/poe1/economy/covenshc/unique-armours/stasis-prison-carnal-armour-6l"
    );
    // the variant is part of the key
    assert!(db.find(&id("UNIQUE", "Stasis Prison", None)).is_none());
    assert!(
        db.find(&id("ITEM", "Stasis Prison", Some("Carnal Armour, 6L")))
            .is_none()
    );
}

#[test]
fn page_names_drop_accents_like_apt() {
    let json = r#"{"itemOverviews":[{"type":"UniqueWeapon","lines":[{"name":"Maelström of Chaos","chaos":2,"graph":[]}]}]}"#;
    let db = PriceDb::parse("Covens", json).expect("decodes");
    let entry = db
        .find(&id("UNIQUE", "Maelström of Chaos", None))
        .expect("listed");
    assert_eq!(
        entry.url,
        "https://poe.ninja/poe1/economy/covens/unique-weapons/maelstrom-of-chaos"
    );
}

#[test]
fn league_ids_on_poe_ninja() {
    assert_eq!(league_url_id("Standard"), "standard");
    assert_eq!(league_url_id("Covens"), "covens");
    assert_eq!(league_url_id("Hardcore Covens"), "covenshc");
    assert_eq!(
        overviews_url("Hardcore Covens"),
        "https://poe.ninja/poe1/api/economy/current/dense/overviews?league=Hardcore%20Covens&language=en"
    );
}

#[test]
fn trade_leagues_skip_ssf_ruthless_and_permanent_hardcore() {
    let api: Vec<ApiLeague> = serde_json::from_str(&fixture("leagues.json")).expect("decodes");
    let leagues = trade_leagues(&api);
    let ids: Vec<&str> = leagues.iter().map(|l| l.id.as_str()).collect();
    assert_eq!(ids, ["Standard", "Covens", "Hardcore Covens"]);

    // a dead league falls back to the challenge league
    assert_eq!(
        select(&leagues, Some("Mercenaries")).as_deref(),
        Some("Covens")
    );
    assert_eq!(select(&leagues, None).as_deref(), Some("Covens"));
    assert_eq!(
        select(&leagues, Some("Standard")).as_deref(),
        Some("Standard")
    );
    assert_eq!(
        select(&leagues, Some("My League (PL1234)")).as_deref(),
        Some("My League (PL1234)")
    );
    let standard_only = [League {
        id: "Standard".into(),
        is_popular: true,
    }];
    assert_eq!(
        select(&standard_only, Some("Gone")).as_deref(),
        Some("Standard")
    );

    assert!(is_private_league("Ruthless Covens"));
    assert!(is_private_league("My League (PL1234)"));
    assert!(!is_private_league("Covens"));
    assert!(is_popular(&leagues, "Covens"));
    assert!(!is_popular(&leagues, "My League (PL1234)"));
}

#[test]
fn currency_and_rounding_like_apt() {
    let rate = Some(200.0);
    assert_eq!(auto_currency(50.0, rate).currency, Currency::Chaos);
    let around = auto_currency(195.0, rate);
    assert_eq!((around.min, around.currency), (1.0, Currency::Div));
    let many = auto_currency(1000.0, rate);
    assert_eq!((many.min, many.currency), (5.0, Currency::Div));

    assert_eq!(display_rounding(5.25, false), "5\u{200A}.\u{200A}3");
    assert_eq!(display_rounding(5.0, false), "5");
    assert_eq!(display_rounding(123.6, false), "124");
    assert_eq!(display_rounding(0.25, true), "1\u{200A}/\u{200A}4");
    assert_eq!(display_rounding(0.0, true), "0");
    assert_eq!(display_rounding(-12.5, false), "-12");
    assert_eq!(to_fixed(5.25, 1), "5.3");
    assert_eq!(to_fixed(1.005, 2), "1.00");
    assert_eq!(to_fixed(9.96, 1), "10.0");
    assert_eq!(to_fixed(-2.5, 0), "-3");
    assert_eq!(to_fixed(0.0001, 2), "0.00");
}

#[test]
fn trend_of_the_week() {
    let up = delta_from_graph(&[
        Some(1.0),
        Some(2.0),
        Some(3.0),
        Some(4.0),
        Some(5.0),
        Some(6.0),
        Some(7.0),
    ])
    .expect("trend");
    assert_eq!(up.forecast, Forecast::Up);
    // sample standard deviation of 1..7 is 2.16, doubled and rounded
    assert_eq!(up.text, "4\u{2009}%");
    let down = delta_from_graph(&[
        Some(1.0),
        Some(-1.0),
        None,
        Some(2.0),
        Some(-3.0),
        Some(-1.0),
        Some(-2.0),
    ])
    .expect("trend");
    assert_eq!(down.forecast, Forecast::Const, "only 6 points");
    let down = delta_from_graph(&[
        Some(1.0),
        Some(1.0),
        Some(-1.0),
        Some(2.0),
        Some(-3.0),
        Some(-1.0),
        Some(-2.0),
    ])
    .expect("trend");
    assert_eq!(down.forecast, Forecast::Down);
    assert!(delta_from_graph(&[Some(1.0), None]).is_none());
    assert!(delta_from_graph(&[]).is_none());
}

#[test]
fn market_ratios_like_apt() {
    let rate = Some(200.0);
    let cheap = market_ratio_chaos(0.5, rate).expect("chaos");
    assert_eq!((cheap.exchange_amount, cheap.item_amount), (10.0, 20.0));
    let mid = market_ratio_chaos(2.0, rate).expect("chaos");
    assert_eq!((mid.exchange_amount, mid.item_amount), (20.0, 10.0));
    let dear = market_ratio_chaos(50.0, rate).expect("chaos");
    assert_eq!((dear.exchange_amount, dear.item_amount), (50.0, 1.0));
    assert!(market_ratio_chaos(300.0, rate).is_none());

    let div = market_ratio_divine(400.0, rate).expect("divine");
    assert_eq!((div.exchange_amount, div.item_amount), (2.0, 1.0));
    let small = market_ratio_divine(20.0, rate).expect("divine");
    assert_eq!((small.exchange_amount, small.item_amount), (1.0, 10.0));
    assert!(market_ratio_divine(20.0, None).is_none());
}
