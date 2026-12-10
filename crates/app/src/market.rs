//! Leagues and poe.ninja prices, loaded on a thread (`useLeagues` and `usePoeninja` of APT).

use poe_trade::client::{UreqTransport, get_text};
use poe_trade::leagues::{ApiLeague, LEAGUES_URL, League, is_popular, select, trade_leagues};
use poe_trade::prices::{
    INTEREST_SPAN_S, PriceDb, RETRY_INTERVAL_S, UPDATE_INTERVAL_S, overviews_url,
};
use std::sync::Arc;
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

/// What the market learned.
#[derive(Debug, Clone)]
pub enum MarketEvent {
    /// The trade leagues, and the league to use (the configured one, or a fallback).
    Leagues {
        list: Vec<League>,
        selected: Option<String>,
    },
    /// Prices of the selected league; `None` while a new league loads.
    Prices(Option<Arc<PriceDb>>),
}

enum Command {
    /// A price check opened (`queuePricesFetch`).
    Interest,
    /// The player chose a league.
    League(String),
}

/// Handle on the market thread; dropping it stops the thread.
pub struct Market {
    commands: Sender<Command>,
}

impl Market {
    /// Starts loading the leagues, then the prices of `league`.
    pub fn start(league: Option<String>, emit: impl Fn(MarketEvent) + Send + 'static) -> Self {
        let (commands, inbox) = mpsc::channel();
        std::thread::Builder::new()
            .name("market".into())
            .spawn(move || {
                let mut state = State {
                    transport: UreqTransport::default(),
                    leagues: None,
                    league,
                    last_update: None,
                    last_interest: None,
                };
                state.load_leagues(&emit);
                loop {
                    match inbox.recv_timeout(Duration::from_secs(RETRY_INTERVAL_S)) {
                        Ok(Command::Interest) => {
                            state.last_interest = Some(Instant::now());
                            state.load_prices(&emit, false);
                        }
                        Ok(Command::League(id)) => {
                            state.league = Some(id);
                            emit(MarketEvent::Prices(None));
                            state.load_prices(&emit, true);
                        }
                        Err(RecvTimeoutError::Timeout) => {
                            if state.leagues.is_none() {
                                state.load_leagues(&emit);
                            } else {
                                state.load_prices(&emit, false);
                            }
                        }
                        Err(RecvTimeoutError::Disconnected) => break,
                    }
                }
            })
            .expect("spawn the market thread");
        Self { commands }
    }

    /// A price check opened: prices are refreshed while the player checks items.
    pub fn interest(&self) {
        let _ = self.commands.send(Command::Interest);
    }

    pub fn select_league(&self, id: &str) {
        let _ = self.commands.send(Command::League(id.to_owned()));
    }
}

struct State {
    transport: UreqTransport,
    leagues: Option<Vec<League>>,
    league: Option<String>,
    last_update: Option<Instant>,
    last_interest: Option<Instant>,
}

impl State {
    fn load_leagues(&mut self, emit: &impl Fn(MarketEvent)) {
        let api: Vec<ApiLeague> = match get_text(&self.transport, LEAGUES_URL)
            .map_err(|e| e.to_string())
            .and_then(|text| serde_json::from_str(&text).map_err(|e| e.to_string()))
        {
            Ok(api) => api,
            Err(e) => {
                tracing::warn!("cannot load the leagues: {e}");
                return;
            }
        };
        let list = trade_leagues(&api);
        self.league = select(&list, self.league.as_deref());
        tracing::info!(league = ?self.league, count = list.len(), "leagues loaded");
        emit(MarketEvent::Leagues {
            list: list.clone(),
            selected: self.league.clone(),
        });
        self.leagues = Some(list);
        // `watch(leagues.selectedId)`: the league is known, load its prices
        self.load_prices(emit, true);
    }

    /// `load`: only popular leagues, and while the player checks prices.
    fn load_prices(&mut self, emit: &impl Fn(MarketEvent), force: bool) {
        let (Some(leagues), Some(league)) = (&self.leagues, &self.league) else {
            return;
        };
        if !is_popular(leagues, league) {
            return;
        }
        let since = |t: Option<Instant>| t.map_or(Duration::MAX, |t| t.elapsed());
        if !force
            && (since(self.last_update) < Duration::from_secs(UPDATE_INTERVAL_S)
                || since(self.last_interest) > Duration::from_secs(INTEREST_SPAN_S))
        {
            return;
        }
        let started = Instant::now();
        let db = get_text(&self.transport, &overviews_url(league))
            .map_err(|e| e.to_string())
            .and_then(|text| PriceDb::parse(league, &text).map_err(|e| e.to_string()));
        match db {
            Ok(db) => {
                tracing::info!(
                    %league,
                    rate = ?db.xchg_rate(),
                    elapsed_ms = started.elapsed().as_millis(),
                    "prices loaded"
                );
                self.last_update = Some(Instant::now());
                emit(MarketEvent::Prices(Some(Arc::new(db))));
            }
            Err(e) => tracing::warn!("cannot load the prices of {league}: {e}"),
        }
    }
}
