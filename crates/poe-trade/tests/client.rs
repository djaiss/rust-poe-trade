//! Trade client without the network: cache, rate limits, 429 and error answers.

use poe_trade::client::{Clock, Error, HttpRequest, HttpResponse, TradeClient, Transport};
use serde_json::json;
use std::collections::HashMap;
use std::sync::Mutex;

#[derive(Default)]
struct FakeClock(Mutex<f64>);

impl Clock for &FakeClock {
    fn now_ms(&self) -> f64 {
        *self.0.lock().expect("clock")
    }
    fn sleep_ms(&self, ms: f64) {
        *self.0.lock().expect("clock") += ms;
    }
}

/// Answers from a queue and records what was sent, with the time it was sent at.
struct FakeTransport<'c> {
    clock: &'c FakeClock,
    answers: Mutex<Vec<HttpResponse>>,
    sent: Mutex<Vec<(f64, HttpRequest)>>,
}

impl<'c> FakeTransport<'c> {
    fn new(clock: &'c FakeClock, answers: Vec<HttpResponse>) -> Self {
        Self {
            clock,
            answers: Mutex::new(answers.into_iter().rev().collect()),
            sent: Mutex::default(),
        }
    }
}

impl Transport for &FakeTransport<'_> {
    fn send(&self, request: &HttpRequest) -> Result<HttpResponse, Error> {
        self.sent
            .lock()
            .expect("sent")
            .push((self.clock.now_ms(), request.clone()));
        Ok(self
            .answers
            .lock()
            .expect("answers")
            .pop()
            .expect("an answer"))
    }
}

fn answer(status: u16, body: &serde_json::Value, extra: &[(&str, &str)]) -> HttpResponse {
    let mut headers: HashMap<String, String> = HashMap::from([
        ("x-rate-limit-rules".to_owned(), "Ip".to_owned()),
        ("x-rate-limit-ip".to_owned(), "1:4:60".to_owned()),
        ("x-rate-limit-ip-state".to_owned(), "1:4:0".to_owned()),
    ]);
    for (k, v) in extra {
        headers.insert((*k).to_owned(), (*v).to_owned());
    }
    HttpResponse {
        status,
        headers,
        body: body.to_string(),
    }
}

fn search_answer(id: &str) -> HttpResponse {
    answer(
        200,
        &json!({ "id": id, "result": ["a", "b"], "total": 2 }),
        &[],
    )
}

fn listing(id: &str) -> serde_json::Value {
    json!({
        "id": id,
        "item": { "ilvl": 84, "properties": [{ "values": [["20", 0]], "type": 5 }] },
        "listing": {
            "indexed": "2026-01-01T00:00:00Z",
            "price": { "amount": 3, "currency": "chaos" },
            "account": { "name": "Seller", "lastCharacterName": "Char", "online": {} }
        }
    })
}

#[test]
fn search_posts_the_query_and_caches_it() {
    let clock = FakeClock::default();
    let transport = FakeTransport::new(&clock, vec![search_answer("Q1")]);
    let client = TradeClient::with(&transport, &clock, 0.0);
    let body = json!({ "query": { "status": { "option": "securable" } } });

    let first = client.search(&body, "Settlers League").expect("search");
    let again = client.search(&body, "Settlers League").expect("cached");
    assert_eq!(first, again);
    assert_eq!(first.id, "Q1");

    let sent = transport.sent.lock().expect("sent");
    assert_eq!(sent.len(), 1, "the second search comes from the cache");
    let request = &sent[0].1;
    assert_eq!(request.method, "POST");
    assert_eq!(
        request.url,
        "https://www.pathofexile.com/api/trade/search/Settlers%20League"
    );
    assert_eq!(request.body.as_deref(), Some(body.to_string().as_str()));
    assert_eq!(
        client.search_url("Settlers League", "Q1"),
        "https://www.pathofexile.com/trade/search/Settlers%20League/Q1"
    );
}

#[test]
fn cache_expires_after_five_minutes() {
    let clock = FakeClock::default();
    let transport = FakeTransport::new(&clock, vec![search_answer("Q1"), search_answer("Q2")]);
    let client = TradeClient::with(&transport, &clock, 0.0);
    let body = json!({});
    client.search(&body, "Standard").expect("search");
    (&clock).sleep_ms(300_001.0);
    assert_eq!(client.search(&body, "Standard").expect("search").id, "Q2");
}

#[test]
fn fetches_wait_for_the_limiter() {
    let clock = FakeClock::default();
    let fetch = |id: &str| answer(200, &json!({ "result": [listing(id), null] }), &[]);
    let transport = FakeTransport::new(&clock, vec![fetch("a"), fetch("b")]);
    let client = TradeClient::with(&transport, &clock, 0.0);

    let first = client
        .fetch("Q1", &["a".to_owned()], "Seller")
        .expect("fetch");
    client
        .fetch("Q1", &["b".to_owned()], "Seller")
        .expect("fetch");

    // null listings are dropped, the listing is mapped like APT
    assert_eq!(first.len(), 1);
    assert_eq!(first[0].level.as_deref(), Some("20"));
    assert_eq!(first[0].item_level.as_deref(), Some("84"));
    assert!(first[0].is_mine);

    // the server allows 1 fetch per 4 s: the second one waited
    let sent = transport.sent.lock().expect("sent");
    assert_eq!(
        sent[0].1.url,
        "https://www.pathofexile.com/api/trade/fetch/a?query=Q1"
    );
    assert_eq!(sent[1].0 - sent[0].0, 4_000.0);
}

#[test]
fn site_errors_and_retry_after() {
    let clock = FakeClock::default();
    let limited = answer(
        429,
        &json!({ "error": { "code": 3, "message": "Rate limit exceeded" } }),
        &[("retry-after", "60")],
    );
    let transport = FakeTransport::new(&clock, vec![limited]);
    let client = TradeClient::with(&transport, &clock, 0.0);

    let err = client.search(&json!({}), "Standard").expect_err("429");
    assert_eq!(err.to_string(), "Rate limit exceeded");

    // the next search is refused instead of queued for a minute
    let err = client
        .search(&json!({ "x": 1 }), "Standard")
        .expect_err("blocked");
    assert!(matches!(err, Error::RateLimited(_)), "{err}");
    assert_eq!(err.to_string(), "Retry after 60 seconds");
    assert_eq!(transport.sent.lock().expect("sent").len(), 1);
}

#[test]
fn exchange_posts_to_the_bulk_api() {
    let clock = FakeClock::default();
    let body = json!({ "id": "X1", "total": 1, "result": { "k": {
        "id": "k",
        "listing": {
            "indexed": "2026-01-01T00:00:00Z",
            "offers": [{ "exchange": { "currency": "chaos", "amount": 5 },
                         "item": { "amount": 10, "stock": 200 } }],
            "account": { "name": "Seller", "online": { "status": "afk" } }
        }
    } } });
    let transport = FakeTransport::new(&clock, vec![answer(200, &body, &[])]);
    let client = TradeClient::with(&transport, &clock, 0.0);
    let query = json!({ "engine": "new" });
    let result = client.exchange(&query, "Standard").expect("exchange");
    client.exchange(&query, "Standard").expect("cached");
    assert_eq!(result.id, "X1");
    assert_eq!(result.result[0].listing.offers[0].item.stock, 200.0);
    let sent = transport.sent.lock().expect("sent");
    assert_eq!(sent.len(), 1);
    assert_eq!(
        sent[0].1.url,
        "https://www.pathofexile.com/api/trade/exchange/Standard"
    );
    assert_eq!(
        client.exchange_url("Standard", "X1"),
        "https://www.pathofexile.com/trade/exchange/Standard/X1"
    );
}

#[test]
fn links_carry_the_query() {
    let clock = FakeClock::default();
    let transport = FakeTransport::new(&clock, vec![]);
    let client = TradeClient::with(&transport, &clock, 0.0);
    let body = json!({ "query": { "status": { "option": "online" } } });
    assert_eq!(
        client.search_link("Hardcore Covens", &body),
        "https://www.pathofexile.com/trade/search/Hardcore%20Covens?q=%7B%22query%22%3A%7B%22status%22%3A%7B%22option%22%3A%22online%22%7D%7D%7D"
    );
    assert!(client.exchange_link("Covens", &body).starts_with(
        "https://www.pathofexile.com/trade/exchange/Covens?q=%7B%22exchange%22%3A%7B%22status"
    ));
}
