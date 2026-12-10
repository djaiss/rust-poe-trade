//! Trade site client, port of `requestTradeResultList` and `requestResults`
//! (`trade/pathofexile-trade.ts`) with the session cache of `trade/Cache.ts`.
//!
//! Requests go through the rate limiter: the client sleeps until every known rule allows the
//! request, and refuses a search that would queue (`preventQueueCreation`). HTTP goes through
//! [`Transport`], so tests run without the network.

use crate::query::bulk::ExchangeResult;
use crate::query::results::{FetchResult, PricingResult, SearchResult, to_pricing_result};
use crate::rate_limit::{EndpointLimits, RetryAfter, prevent_queue_creation};
use serde::Deserialize;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// `CACHE_TTL` of `Cache.ts`, in seconds.
const CACHE_TTL_S: f64 = 300.0;

/// Generic `User-Agent`: the tool and its version, nothing about the user.
pub const USER_AGENT: &str = concat!("rust-poe-trade/", env!("CARGO_PKG_VERSION"));

/// The trade site endpoint (`poeWebApi()` for English).
pub const DEFAULT_ENDPOINT: &str = "www.pathofexile.com";

#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The rate limits forbid the request for now.
    #[error(transparent)]
    RateLimited(#[from] RetryAfter),
    /// The trade site answered with `{ error: { message } }`.
    #[error("{0}")]
    Api(String),
    #[error("HTTP {0}")]
    Status(u16),
    #[error("network: {0}")]
    Network(String),
    #[error("unexpected answer: {0}")]
    Decode(#[from] serde_json::Error),
}

/// A request as the transport sends it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpRequest {
    pub method: &'static str,
    pub url: String,
    pub body: Option<String>,
}

/// An answer: status, lower-case header names, body.
#[derive(Debug, Clone, Default)]
pub struct HttpResponse {
    pub status: u16,
    pub headers: HashMap<String, String>,
    pub body: String,
}

/// Sends HTTP requests.
pub trait Transport: Send + Sync {
    /// # Errors
    ///
    /// Network failures; HTTP error statuses are answers, not errors.
    fn send(&self, request: &HttpRequest) -> Result<HttpResponse, Error>;
}

/// Time source, so tests do not sleep.
pub trait Clock: Send + Sync {
    /// Milliseconds on a monotonic clock.
    fn now_ms(&self) -> f64;
    fn sleep_ms(&self, ms: f64);
}

/// The system clock.
#[derive(Debug)]
pub struct SystemClock(Instant);

impl Default for SystemClock {
    fn default() -> Self {
        Self(Instant::now())
    }
}

impl Clock for SystemClock {
    fn now_ms(&self) -> f64 {
        self.0.elapsed().as_secs_f64() * 1000.0
    }
    fn sleep_ms(&self, ms: f64) {
        std::thread::sleep(Duration::from_secs_f64(ms.max(0.0) / 1000.0));
    }
}

/// HTTP through `ureq` and `rustls`.
#[derive(Debug)]
pub struct UreqTransport(ureq::Agent);

impl Default for UreqTransport {
    fn default() -> Self {
        let agent = ureq::Agent::config_builder()
            .user_agent(USER_AGENT)
            .http_status_as_error(false)
            .timeout_global(Some(Duration::from_secs(20)))
            .build()
            .into();
        Self(agent)
    }
}

impl Transport for UreqTransport {
    fn send(&self, request: &HttpRequest) -> Result<HttpResponse, Error> {
        let net = |e: ureq::Error| Error::Network(e.to_string());
        let mut response = match (request.method, &request.body) {
            ("POST", Some(body)) => self
                .0
                .post(&request.url)
                .header("Accept", "application/json")
                .header("Content-Type", "application/json")
                .send(body.as_bytes())
                .map_err(net)?,
            _ => self
                .0
                .get(&request.url)
                .header("Accept", "application/json")
                .call()
                .map_err(net)?,
        };
        let headers = response
            .headers()
            .iter()
            .filter_map(|(k, v)| {
                Some((k.as_str().to_ascii_lowercase(), v.to_str().ok()?.to_owned()))
            })
            .collect();
        // poe.ninja's overviews weigh a few MB, above ureq's default limit
        let body = response
            .body_mut()
            .with_config()
            .limit(64 * 1024 * 1024)
            .read_to_string()
            .map_err(net)?;
        Ok(HttpResponse {
            status: response.status().as_u16(),
            headers,
            body,
        })
    }
}

/// `RATE_LIMIT_RULES`: one set of limits per endpoint.
#[derive(Debug, Default)]
struct Limits {
    search: EndpointLimits,
    fetch: EndpointLimits,
    exchange: EndpointLimits,
}

#[derive(Debug, Clone, Copy)]
enum Kind {
    Search,
    Fetch,
    Exchange,
}

/// `TradeResponse<T>`: the answer, or `{ error: { message } }`.
#[derive(Deserialize)]
struct ErrorBody {
    error: Option<ApiError>,
}

#[derive(Deserialize)]
struct ApiError {
    message: String,
}

#[derive(Deserialize)]
struct FetchBody {
    result: Vec<Option<FetchResult>>,
}

/// Rate-limited, cached access to the trade site.
pub struct TradeClient<T: Transport = UreqTransport, C: Clock = SystemClock> {
    transport: T,
    clock: C,
    endpoint: String,
    /// `apiLatencySeconds`, added to the server's windows.
    api_latency_s: f64,
    limits: Mutex<Limits>,
    searches: Mutex<HashMap<String, (f64, SearchResult)>>,
    fetches: Mutex<HashMap<String, (f64, Vec<FetchResult>)>>,
    exchanges: Mutex<HashMap<String, (f64, ExchangeResult)>>,
}

impl TradeClient {
    /// A client of the official site with `apiLatencySeconds` (2 by default in APT).
    #[must_use]
    pub fn new(api_latency_s: f64) -> Self {
        Self::with(
            UreqTransport::default(),
            SystemClock::default(),
            api_latency_s,
        )
    }
}

impl<T: Transport, C: Clock> TradeClient<T, C> {
    #[must_use]
    pub fn with(transport: T, clock: C, api_latency_s: f64) -> Self {
        Self {
            transport,
            clock,
            endpoint: DEFAULT_ENDPOINT.to_owned(),
            api_latency_s,
            limits: Mutex::default(),
            searches: Mutex::default(),
            fetches: Mutex::default(),
            exchanges: Mutex::default(),
        }
    }

    /// The trade site link of a search (`TradeLinks.vue`).
    #[must_use]
    pub fn search_url(&self, league: &str, query_id: &str) -> String {
        format!(
            "https://{}/trade/search/{}/{query_id}",
            self.endpoint,
            encode(league)
        )
    }

    /// `requestTradeResultList`: `POST /api/trade/search/{league}`.
    ///
    /// # Errors
    ///
    /// Rate limits, network, or the site's error message.
    pub fn search(&self, body: &Value, league: &str) -> Result<SearchResult, Error> {
        let key = serde_json::to_string(&(body, league))?;
        if let Some(hit) = cached(&self.searches, &key, self.clock.now_ms()) {
            return Ok(hit);
        }
        {
            let limits = lock(&self.limits);
            prevent_queue_creation(
                &[(1, &limits.search), (1, &limits.fetch)],
                self.clock.now_ms(),
            )?;
        }
        let request = HttpRequest {
            method: "POST",
            url: format!(
                "https://{}/api/trade/search/{}",
                self.endpoint,
                encode(league)
            ),
            body: Some(serde_json::to_string(body)?),
        };
        let response = self.send(Kind::Search, &request)?;
        let result: SearchResult = serde_json::from_str(&response)?;
        lock(&self.searches).insert(
            key,
            (self.clock.now_ms() + CACHE_TTL_S * 1000.0, result.clone()),
        );
        Ok(result)
    }

    /// `makeTradeLink` of `CheckedItem.vue`: the search on the site, before any request.
    #[must_use]
    pub fn search_link(&self, league: &str, body: &Value) -> String {
        format!(
            "https://{}/trade/search/{}?q={}",
            self.endpoint,
            encode(league),
            encode(&body.to_string())
        )
    }

    /// `makeTradeLink` of `TradeBulk.vue`: `{ exchange: body.query }`.
    #[must_use]
    pub fn exchange_link(&self, league: &str, body: &Value) -> String {
        let query = serde_json::json!({ "exchange": body.get("query") });
        format!(
            "https://{}/trade/exchange/{}?q={}",
            self.endpoint,
            encode(league),
            encode(&query.to_string())
        )
    }

    /// The bulk exchange link of a search (`TradeLinks.vue`).
    #[must_use]
    pub fn exchange_url(&self, league: &str, query_id: &str) -> String {
        format!(
            "https://{}/trade/exchange/{}/{query_id}",
            self.endpoint,
            encode(league)
        )
    }

    /// `requestTradeResultList` of `pathofexile-bulk.ts`: `POST /api/trade/exchange/{league}`.
    ///
    /// # Errors
    ///
    /// Rate limits, network, or the site's error message.
    pub fn exchange(&self, body: &Value, league: &str) -> Result<ExchangeResult, Error> {
        let key = serde_json::to_string(&(body, league))?;
        if let Some(hit) = cached(&self.exchanges, &key, self.clock.now_ms()) {
            return Ok(hit);
        }
        {
            let limits = lock(&self.limits);
            prevent_queue_creation(&[(1, &limits.exchange)], self.clock.now_ms())?;
        }
        let request = HttpRequest {
            method: "POST",
            url: format!(
                "https://{}/api/trade/exchange/{}",
                self.endpoint,
                encode(league)
            ),
            body: Some(serde_json::to_string(body)?),
        };
        let response = self.send(Kind::Exchange, &request)?;
        let result: ExchangeResult = serde_json::from_str(&response)?;
        lock(&self.exchanges).insert(
            key,
            (self.clock.now_ms() + CACHE_TTL_S * 1000.0, result.clone()),
        );
        Ok(result)
    }

    /// `requestResults`: `GET /api/trade/fetch/{ids}?query={id}` (10 ids at most).
    ///
    /// # Errors
    ///
    /// Network, or the site's error message.
    pub fn fetch(
        &self,
        query_id: &str,
        ids: &[String],
        account_name: &str,
    ) -> Result<Vec<PricingResult>, Error> {
        let key = ids.join(",");
        let results = if let Some(hit) = cached(&self.fetches, &key, self.clock.now_ms()) {
            hit
        } else {
            let request = HttpRequest {
                method: "GET",
                url: format!(
                    "https://{}/api/trade/fetch/{key}?query={}",
                    self.endpoint,
                    encode(query_id)
                ),
                body: None,
            };
            let response = self.send(Kind::Fetch, &request)?;
            let body: FetchBody = serde_json::from_str(&response)?;
            let results: Vec<FetchResult> = body.result.into_iter().flatten().collect();
            lock(&self.fetches).insert(
                key,
                (self.clock.now_ms() + CACHE_TTL_S * 1000.0, results.clone()),
            );
            results
        };
        let now = unix_now();
        Ok(results
            .iter()
            .map(|r| to_pricing_result(r, account_name, now))
            .collect())
    }

    /// Waits for the limiter, sends, syncs the limits with the answer; returns the body.
    fn send(&self, kind: Kind, request: &HttpRequest) -> Result<String, Error> {
        // RateLimiter.waitMulti
        loop {
            let now = self.clock.now_ms();
            let wait = {
                let mut limits = lock(&self.limits);
                let limits = endpoint(&mut limits, kind);
                let wait = limits.wait_time(now);
                if wait <= 0.0 {
                    limits.borrow(now);
                }
                wait
            };
            if wait <= 0.0 {
                break;
            }
            self.clock.sleep_ms(wait);
        }

        let response = self.transport.send(request)?;
        let now = self.clock.now_ms();
        {
            let mut limits = lock(&self.limits);
            let limits = endpoint(&mut limits, kind);
            limits.adjust(
                |name| response.headers.get(name).map(String::as_str),
                self.api_latency_s,
                now,
            );
            if response.status == 429
                && let Some(seconds) = response
                    .headers
                    .get("retry-after")
                    .and_then(|s| s.trim().parse::<f64>().ok())
            {
                limits.retry_after(seconds, now);
            }
        }
        if let Ok(ErrorBody { error: Some(e) }) = serde_json::from_str::<ErrorBody>(&response.body)
        {
            return Err(Error::Api(e.message));
        }
        if !(200..300).contains(&response.status) {
            return Err(Error::Status(response.status));
        }
        Ok(response.body)
    }
}

fn endpoint(limits: &mut Limits, kind: Kind) -> &mut EndpointLimits {
    match kind {
        Kind::Search => &mut limits.search,
        Kind::Fetch => &mut limits.fetch,
        Kind::Exchange => &mut limits.exchange,
    }
}

fn lock<V>(m: &Mutex<V>) -> std::sync::MutexGuard<'_, V> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn cached<V: Clone>(cache: &Mutex<HashMap<String, (f64, V)>>, key: &str, now: f64) -> Option<V> {
    let mut cache = lock(cache);
    cache.retain(|_, (expires, _)| *expires > now);
    cache.get(key).map(|(_, v)| v.clone())
}

/// A GET outside the trade API (leagues, poe.ninja): no rate limiter, as `Host.proxy` of APT.
///
/// # Errors
///
/// Network, or a status other than 200.
pub fn get_text<T: Transport>(transport: &T, url: &str) -> Result<String, Error> {
    let response = transport.send(&HttpRequest {
        method: "GET",
        url: url.to_owned(),
        body: None,
    })?;
    if response.status == 200 {
        Ok(response.body)
    } else {
        Err(Error::Status(response.status))
    }
}

/// The current Unix time in seconds, for relative dates.
#[must_use]
pub fn unix_now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()
        .and_then(|d| i64::try_from(d.as_secs()).ok())
        .unwrap_or(0)
}

/// Percent-encodes a path segment (league names contain spaces).
fn encode(segment: &str) -> String {
    let mut out = String::with_capacity(segment.len());
    for b in segment.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(char::from(b));
        } else {
            const HEX: &[u8; 16] = b"0123456789ABCDEF";
            out.push('%');
            out.push(char::from(HEX[usize::from(b >> 4)]));
            out.push(char::from(HEX[usize::from(b & 0xF)]));
        }
    }
    out
}
