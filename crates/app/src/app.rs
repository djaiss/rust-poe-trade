//! The iced program: no window at rest, a layer-shell surface per price check.
//!
//! Shortcut → copy → clipboard → parse → window → search (T053). Hyprland events, global
//! shortcuts, cursor polls and signals arrive as [`External`] messages.

use crate::config::Config;
use crate::market::{Market, MarketEvent};
use crate::price_check::{BulkResults, CheckedItem, Have, ItemError, NotReady, Search, parse_item};
use crate::search::SearchEvent;
use crate::session::{Effect, Input, Mode, Sessions};
use crate::ui::{self, Action, Panel};
use hypr::binds::Binds;
use hypr::global_shortcuts::{Shortcut, ShortcutEvent};
use hypr::input::CopyMode;
use hypr::ipc::{CursorPos, Monitor};
use hypr::tracker::CursorPoller;
use hypr::{GameWindow, Hyprland};
use iced::futures::{SinkExt, channel::mpsc};
use iced::keyboard::{self, Key, key::Named};
use iced::widget::{column, container, mouse_area};
use iced::{Element, Length, Subscription, Task};
use iced_layershell::build_pattern::daemon;
use iced_layershell::reexport::IcedId;
use iced_layershell::settings::{LayerShellSettings, Settings, StartMode};
use iced_layershell::to_layer_message;
use poe_trade::client::TradeClient;
use poe_trade::leagues::League;
use poe_trade::prices::PriceDb;
use poe_trade::query::TradeMode;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

/// Events coming from outside iced, bridged into messages.
#[derive(Debug, Clone)]
pub enum External {
    Hyprland(hypr::Event),
    Shortcut(ShortcutEvent),
    Cursor {
        generation: u64,
        pos: CursorPos,
    },
    /// `RPT_DEBUG_ITEM`: opens the window with this item text, without the game.
    DebugItem(String),
    /// Leagues and prices loaded.
    Market(MarketEvent),
    Shutdown,
}

/// What a shortcut press gathered before the copy.
#[derive(Debug, Clone)]
pub struct Copy {
    mode: Mode,
    origin: CursorPos,
    game: GameWindow,
    monitor: Monitor,
    pressed_at: Instant,
}

#[to_layer_message(multi)]
#[derive(Debug, Clone)]
pub enum Message {
    External(External),
    /// The item text was read (or not) after a shortcut.
    Copied(Copy, Result<String, String>),
    Ui(Action),
    Key(keyboard::Event),
    Search {
        generation: u64,
        /// Which search of the window: an edit of the filters outdates the running one.
        seq: u64,
        event: SearchEvent,
    },
}

/// The content of the window.
enum View {
    Item(Box<CheckedItem>),
    Error(ItemError),
    Message(String),
}

pub struct App {
    config: Config,
    hypr: Hyprland,
    binds: Binds<Hyprland>,
    client: Arc<TradeClient>,
    sessions: Sessions,
    /// Generation of the open window, read by background searches and cursor polls.
    current: Arc<AtomicU64>,
    /// The search shown; bumped by a new search and by an edit that hides the results.
    search_seq: Arc<AtomicU64>,
    window: Option<IcedId>,
    view: Option<View>,
    game: Option<GameWindow>,
    poller: Option<CursorPoller>,
    events: std::sync::mpsc::Sender<External>,
    copying: bool,
    /// Last release of the hold key: a release before the window opens still counts.
    released_at: Option<Instant>,
    /// `RPT_DEBUG_ITEM`: only shows the window; no binds, no cursor tracking, no focus change,
    /// so a test run leaves the session of the player alone.
    inert: bool,
    market: Option<Market>,
    leagues: Vec<League>,
    prices: Option<Arc<PriceDb>>,
    /// The panel open under the title bar.
    panel: Option<Panel>,
    /// The mode of the item shown, to check it again in another league.
    locked: bool,
}

/// Receiver of [`External`] events, taken once by the subscription. Hashes to a constant so
/// that iced keeps a single subscription alive.
#[derive(Clone)]
struct Inbox(Arc<Mutex<Option<std::sync::mpsc::Receiver<External>>>>);

impl std::hash::Hash for Inbox {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        "external-events".hash(state);
    }
}

/// Starts the threads feeding [`External`] events.
fn start_external_sources(
    hypr: &Hyprland,
) -> std::io::Result<(std::sync::mpsc::Sender<External>, Inbox)> {
    let (tx, rx) = std::sync::mpsc::channel();

    let events = tx.clone();
    if let Err(e) = hypr.listen(move |event| events.send(External::Hyprland(event)).is_ok()) {
        tracing::error!("cannot listen to Hyprland events: {e}");
    }

    let shortcuts = tx.clone();
    if let Err(e) = hypr::global_shortcuts::register(move |event| {
        let _ = shortcuts.send(External::Shortcut(event));
    }) {
        tracing::error!("cannot register the global shortcuts: {e}");
    }

    let mut signals = signal_hook::iterator::Signals::new([
        signal_hook::consts::SIGINT,
        signal_hook::consts::SIGTERM,
    ])?;
    let shutdown = tx.clone();
    std::thread::Builder::new()
        .name("signals".into())
        .spawn(move || {
            if signals.forever().next().is_some() {
                let _ = shutdown.send(External::Shutdown);
            }
        })?;

    Ok((tx, Inbox(Arc::new(Mutex::new(Some(rx))))))
}

/// Forwards the blocking receiver into an iced stream, on a dedicated thread.
fn external_stream(inbox: Inbox) -> impl iced::futures::Stream<Item = Message> {
    iced::stream::channel(16, move |mut output: mpsc::Sender<Message>| async move {
        let Some(rx) = inbox.0.lock().expect("inbox lock").take() else {
            return;
        };
        let (bridge_tx, mut bridge_rx) = mpsc::unbounded();
        std::thread::spawn(move || {
            for event in rx {
                if bridge_tx.unbounded_send(event).is_err() {
                    break;
                }
            }
        });
        while let Some(event) = iced::futures::StreamExt::next(&mut bridge_rx).await {
            if output.send(Message::External(event)).await.is_err() {
                break;
            }
        }
    })
}

/// Runs `job` on a thread and resolves with its result.
fn blocking<T: Send + 'static>(
    job: impl FnOnce() -> T + Send + 'static,
) -> impl Future<Output = T> {
    let (tx, rx) = iced::futures::channel::oneshot::channel();
    std::thread::spawn(move || {
        let _ = tx.send(job());
    });
    async move { rx.await.expect("job thread ended") }
}

impl App {
    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::External(External::Shutdown) => {
                tracing::info!("shutting down");
                self.cleanup();
                iced::exit()
            }
            Message::External(External::Hyprland(event)) => self.on_hyprland(event),
            Message::External(External::Shortcut(event)) => self.on_shortcut(event),
            Message::External(External::Cursor { generation, pos }) => {
                tracing::trace!(?pos, "cursor");
                if self.sessions.is_current(generation) {
                    let effect = self.sessions.handle(Input::Cursor(pos));
                    self.apply(effect)
                } else {
                    Task::none()
                }
            }
            Message::External(External::DebugItem(text)) => self.debug_item(text),
            Message::External(External::Market(event)) => {
                self.on_market(event);
                Task::none()
            }
            Message::Ui(Action::OpenUrl(url)) => {
                open_url(&url);
                Task::none()
            }
            Message::Ui(Action::ToggleRate) => {
                self.toggle_panel(Panel::Rate);
                Task::none()
            }
            Message::Ui(Action::ToggleLeagues) => {
                self.toggle_panel(Panel::Leagues);
                Task::none()
            }
            Message::Ui(Action::SelectLeague(id)) => self.select_league(&id),
            Message::Copied(copy, text) => self.on_copied(&copy, text),
            Message::Ui(Action::Close) => {
                let effect = self.sessions.handle(Input::CloseButton);
                self.apply(effect)
            }
            Message::Ui(Action::ClickInside) => {
                let effect = self.sessions.handle(Input::ClickInside);
                self.apply(effect)
            }
            Message::Ui(Action::Search) => self.start_search(),
            Message::Ui(Action::SelectHave(have)) => self.select_have(have),
            Message::Ui(Action::Edit(edit)) => self.on_edit(edit),
            Message::Ui(Action::OpenTradeSite) => {
                self.open_trade_site();
                Task::none()
            }
            Message::Key(keyboard::Event::KeyPressed { key, modifiers, .. }) => {
                let close = matches!(key, Key::Named(Named::Escape))
                    || (modifiers.control() && key.as_ref() == Key::Character("w"));
                if close {
                    let effect = self.sessions.handle(Input::CloseKey);
                    self.apply(effect)
                } else {
                    Task::none()
                }
            }
            Message::Search {
                generation,
                seq,
                event,
            } => {
                if self.sessions.is_current(generation)
                    && seq == self.search_seq.load(Ordering::Relaxed)
                {
                    self.on_search(event);
                }
                Task::none()
            }
            _ => Task::none(),
        }
    }

    fn on_hyprland(&mut self, event: hypr::Event) -> Task<Message> {
        if self.inert {
            return Task::none();
        }
        match event {
            hypr::Event::ActiveWindow {
                address: Some(address),
            } => {
                let is_game = self.refresh_game().is_some_and(|g| g.address == address);
                self.set_game_focused(is_game);
                let effect = self.sessions.handle(if is_game {
                    Input::GameFocused
                } else {
                    Input::OtherFocused
                });
                self.apply(effect)
            }
            // a layer surface (our window) took the keyboard: nothing changes
            hypr::Event::ActiveWindow { address: None } => Task::none(),
            hypr::Event::CloseWindow { address } => {
                if self.game.as_ref().is_some_and(|g| g.address == address) {
                    self.game = None;
                    self.set_game_focused(false);
                    let effect = self.sessions.handle(Input::OtherFocused);
                    return self.apply(effect);
                }
                Task::none()
            }
            hypr::Event::ConfigReloaded => {
                match self.binds.config_reloaded() {
                    Ok(conflicts) => report_conflicts(&conflicts),
                    Err(e) => tracing::warn!("cannot restore the binds: {e}"),
                }
                Task::none()
            }
        }
    }

    /// The price check binds and the `hold-released` binds exist while the game has the focus:
    /// a release bind added only when the window opens would miss a quick release.
    fn set_game_focused(&mut self, focused: bool) {
        tracing::debug!(focused, inert = self.inert, "game focus");
        if self.inert {
            return;
        }
        let result = self.binds.set_game_focused(focused).and_then(|mut c| {
            c.extend(self.binds.set_holding(focused)?);
            Ok(c)
        });
        match result {
            Ok(conflicts) => report_conflicts(&conflicts),
            Err(e) => tracing::warn!("cannot update the binds: {e}"),
        }
    }

    fn refresh_game(&mut self) -> Option<&GameWindow> {
        let clients = self.hypr.clients().ok()?;
        let monitors = self.hypr.monitors().unwrap_or_default();
        self.game = GameWindow::find(&clients, &monitors, self.config.game_window_class());
        self.game.as_ref()
    }

    fn on_shortcut(&mut self, event: ShortcutEvent) -> Task<Message> {
        tracing::debug!(?event, "shortcut");
        if !event.pressed {
            return Task::none();
        }
        let mode = match event.shortcut {
            Shortcut::PriceCheck => Mode::Quick,
            Shortcut::PriceCheckLocked => Mode::Locked,
            Shortcut::HoldReleased => {
                self.released_at = Some(Instant::now());
                let effect = self.sessions.handle(Input::HoldReleased);
                return self.apply(effect);
            }
        };
        if self.copying {
            return Task::none();
        }
        let pressed_at = Instant::now();
        let (Ok(origin), Some(game)) = (self.hypr.cursor_pos(), self.refresh_game().cloned())
        else {
            tracing::warn!("price check without the game window");
            return Task::none();
        };
        let Some(monitor) = self.hypr.monitors().ok().and_then(|ms| {
            ms.into_iter()
                .find(|m| Some(&m.name) == game.monitor.as_ref())
        }) else {
            tracing::warn!("cannot find the monitor of the game");
            return Task::none();
        };
        self.copying = true;
        let hypr = self.hypr.clone();
        let class = self.config.game_window_class().to_owned();
        let copy_mode = match mode {
            Mode::Quick => CopyMode::Quick,
            Mode::Locked => CopyMode::Locked,
        };
        let copy = Copy {
            mode,
            origin,
            game,
            monitor,
            pressed_at,
        };
        let marker = pressed_at.elapsed().as_nanos()
            ^ std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_nanos());
        Task::perform(
            blocking(move || {
                hypr::clipboard::read_item_text(
                    &hypr::clipboard::WaylandClipboard,
                    || hypr.copy_item(copy_mode, &class),
                    marker,
                )
                .map_err(|e| e.to_string())
            }),
            move |text| Message::Copied(copy.clone(), text),
        )
    }

    fn on_copied(&mut self, copy: &Copy, text: Result<String, String>) -> Task<Message> {
        self.copying = false;
        let text = match text {
            Ok(text) => text,
            Err(e) => {
                // as APT: nothing is shown when no item was copied
                tracing::warn!("no item copied: {e}");
                return Task::none();
            }
        };
        let settings = self.config.price_check();
        let locked = copy.mode == Mode::Locked;
        let view = match parse_item(&text) {
            Err(e) => View::Error(e),
            Ok(item) => match CheckedItem::new(item, &settings, self.config.league_id(), locked) {
                Ok(checked) => View::Item(Box::new(checked)),
                Err(NotReady::NoLeague) => {
                    View::Message("No league selected: set leagueId in the configuration.".into())
                }
                Err(NotReady::Filters(e)) => View::Message(format!("Cannot price this item: {e}")),
            },
        };
        let initial_search = matches!(&view, View::Item(c) if c.initial_search);
        self.view = Some(view);
        self.locked = locked;
        self.panel = None;
        if let Some(market) = &self.market {
            market.interest();
        }

        let font_size = self.config.font_size();
        let session = self
            .sessions
            .open(copy.mode, copy.origin, &copy.game, font_size)
            .clone();
        self.current.store(session.generation, Ordering::Relaxed);
        if self.released_at.is_some_and(|t| t > copy.pressed_at) {
            let _ = self.sessions.handle(Input::HoldReleased);
        }
        self.poller = None;
        if session.tracking() && !self.inert {
            self.start_poller(session.generation);
        }

        let geometry = ui::window::geometry(&session.placement, &copy.game, &copy.monitor);
        let settings = ui::window::settings(geometry, &copy.monitor.name, session.interactive);
        let mut tasks = Vec::new();
        if let Some(old) = self.window.take() {
            tasks.push(Task::done(Message::RemoveWindow(old)));
        }
        let (id, open) = Message::layershell_open(settings);
        self.window = Some(id);
        tasks.push(open);
        tracing::info!(
            elapsed_ms = copy.pressed_at.elapsed().as_secs_f64() * 1000.0,
            "price check window opened"
        );
        if initial_search {
            tasks.push(self.start_search());
        }
        Task::batch(tasks)
    }

    /// Opens a quick window for `text` as if the game had copied it at the cursor.
    fn debug_item(&mut self, text: String) -> Task<Message> {
        let Ok(origin) = self.hypr.cursor_pos() else {
            return Task::none();
        };
        let monitors = self.hypr.monitors().unwrap_or_default();
        let game = self.refresh_game().cloned();
        let Some(monitor) = monitors
            .iter()
            .find(|m| game.as_ref().and_then(|g| g.monitor.as_ref()) == Some(&m.name))
            .or_else(|| monitors.first())
            .cloned()
        else {
            return Task::none();
        };
        let game = game.unwrap_or_else(|| GameWindow {
            address: String::new(),
            x: monitor.x,
            y: monitor.y,
            #[allow(clippy::cast_possible_truncation, reason = "screen sizes")]
            width: (f64::from(monitor.width) / monitor.scale) as i32,
            #[allow(clippy::cast_possible_truncation, reason = "screen sizes")]
            height: (f64::from(monitor.height) / monitor.scale) as i32,
            monitor: Some(monitor.name.clone()),
        });
        tracing::info!(?game, ?monitor, ?origin, "debug item");
        let copy = Copy {
            mode: Mode::Quick,
            origin,
            game,
            monitor,
            pressed_at: Instant::now(),
        };
        self.on_copied(&copy, Ok(text))
    }

    fn start_poller(&mut self, generation: u64) {
        let events = self.events.clone();
        let current = Arc::clone(&self.current);
        match CursorPoller::start(self.hypr.clone(), move |pos| {
            current.load(Ordering::Relaxed) == generation
                && events.send(External::Cursor { generation, pos }).is_ok()
        }) {
            Ok(poller) => self.poller = Some(poller),
            Err(e) => tracing::warn!("cannot track the cursor: {e}"),
        }
    }

    fn apply(&mut self, effect: Effect) -> Task<Message> {
        if effect != Effect::None {
            tracing::debug!(?effect, "session effect");
        }
        match effect {
            Effect::None => Task::none(),
            Effect::MakeInteractive => {
                if !self
                    .sessions
                    .current()
                    .is_some_and(crate::session::Session::tracking)
                {
                    self.poller = None;
                }
                self.window.map_or_else(Task::none, |id| {
                    Task::done(Message::KeyboardInteractivityChange {
                        id,
                        keyboard_interactivity: ui::window::keyboard(true),
                    })
                })
            }
            Effect::Close { focus_game } => {
                self.poller = None;
                self.current.store(0, Ordering::Relaxed);
                self.view = None;
                if focus_game
                    && !self.inert
                    && let Some(game) = &self.game
                    && let Err(e) = self.hypr.focus_window(&game.address)
                {
                    tracing::warn!("cannot focus the game: {e}");
                }
                self.window
                    .take()
                    .map_or_else(Task::none, |id| Task::done(Message::RemoveWindow(id)))
            }
        }
    }

    fn start_search(&mut self) -> Task<Message> {
        let seq = self.search_seq.fetch_add(1, Ordering::Relaxed) + 1;
        let seqs = Arc::clone(&self.search_seq);
        let Some(View::Item(checked)) = &mut self.view else {
            return Task::none();
        };
        let Some(session) = self.sessions.current() else {
            return Task::none();
        };
        let generation = session.generation;
        let preset = checked.active();
        let league = checked.league.clone();
        let account = self.config.account_name().to_owned();
        let client = Arc::clone(&self.client);
        let current = Arc::clone(&self.current);
        if checked.trade_mode == TradeMode::Bulk {
            let have = poe_trade::query::bulk::have_for(&checked.item);
            let body =
                poe_trade::query::bulk::create_bulk_request(&preset.filters, &checked.item, &have);
            checked.search = Search::Searching;
            return spawn_search(generation, seq, current, seqs, move |emit| {
                emit(
                    match crate::search::run_bulk(&client, &body, &league, &have, &account) {
                        Ok(split) => SearchEvent::Bulk(split),
                        Err(e) => SearchEvent::Failed(e),
                    },
                );
            });
        }
        let body =
            match poe_trade::query::trade::create_trade_request(&preset.filters, &preset.stats) {
                Ok(body) => body,
                Err(e) => {
                    checked.search = Search::Failed(e.0.to_owned());
                    return Task::none();
                }
            };
        let collapse_merchant = preset.filters.trade.collapse_merchant;
        checked.search = Search::Searching;
        spawn_search(generation, seq, current, seqs, move |emit| {
            crate::search::run(&client, &body, &league, &account, collapse_merchant, emit);
        })
    }

    /// `selectedCurr` of `TradeBulk.vue`; a currency not loaded yet is asked for alone.
    fn select_have(&mut self, have: Have) -> Task<Message> {
        let Some(View::Item(checked)) = &mut self.view else {
            return Task::none();
        };
        let Search::Bulk(results) = &mut checked.search else {
            return Task::none();
        };
        results.selected = have;
        if results.get(have).is_some() || results.loading {
            return Task::none();
        }
        let Some(session) = self.sessions.current() else {
            return Task::none();
        };
        results.loading = true;
        let generation = session.generation;
        let body = poe_trade::query::bulk::create_bulk_request(
            &checked.active().filters,
            &checked.item,
            &[have.tag()],
        );
        let league = checked.league.clone();
        let account = self.config.account_name().to_owned();
        let client = Arc::clone(&self.client);
        let seq = self.search_seq.load(Ordering::Relaxed);
        let seqs = Arc::clone(&self.search_seq);
        spawn_search(
            generation,
            seq,
            Arc::clone(&self.current),
            seqs,
            move |emit| {
                let event =
                    match crate::search::run_bulk(&client, &body, &league, &[have.tag()], &account)
                    {
                        Ok(mut split) => match split.pop().flatten() {
                            Some(search) => SearchEvent::BulkLoaded(search),
                            None => SearchEvent::Failed("no offers".into()),
                        },
                        Err(e) => SearchEvent::Failed(e),
                    };
                emit(event);
            },
        )
    }

    /// A change of the filters: hide outdated results, or search again for a trade filter.
    fn on_edit(&mut self, edit: crate::edit::Edit) -> Task<Message> {
        let Some(View::Item(checked)) = &mut self.view else {
            return Task::none();
        };
        match checked.apply_edit(edit) {
            crate::edit::Outcome::None => Task::none(),
            crate::edit::Outcome::Stale => {
                // results of a running search would no longer match
                self.search_seq.fetch_add(1, Ordering::Relaxed);
                Task::none()
            }
            crate::edit::Outcome::Research => self.start_search(),
        }
    }

    fn on_search(&mut self, event: SearchEvent) {
        let Some(View::Item(checked)) = &mut self.view else {
            return;
        };
        match event {
            SearchEvent::Found(result) => {
                checked.search = Search::Results {
                    result,
                    listings: Vec::new(),
                    fetching: true,
                };
            }
            SearchEvent::Page(page) => {
                if let Search::Results { listings, .. } = &mut checked.search {
                    listings.extend(page);
                }
            }
            SearchEvent::Done => {
                if let Search::Results { fetching, .. } = &mut checked.search {
                    *fetching = false;
                }
            }
            SearchEvent::Failed(message) => checked.search = Search::Failed(message),
            SearchEvent::Bulk(split) => checked.search = Search::Bulk(BulkResults::new(split)),
            SearchEvent::BulkLoaded(search) => {
                if let Search::Bulk(results) = &mut checked.search {
                    results.loaded(search);
                }
            }
        }
    }

    fn open_trade_site(&self) {
        let Some(View::Item(checked)) = &self.view else {
            return;
        };
        let url = match &checked.search {
            Search::Results { result, .. } => self.client.search_url(&checked.league, &result.id),
            Search::Bulk(results) => match results.get(results.selected) {
                Some(search) => self.client.exchange_url(&checked.league, &search.query_id),
                None => return,
            },
            _ => {
                // `makeTradeLink`: the current filters, not searched yet
                let preset = checked.active();
                if checked.trade_mode == TradeMode::Bulk {
                    let have = match checked.item.info.ref_name.as_str() {
                        "Divine Orb" => vec!["chaos"],
                        _ => vec!["divine"],
                    };
                    let body = poe_trade::query::bulk::create_bulk_request(
                        &preset.filters,
                        &checked.item,
                        &have,
                    );
                    self.client.exchange_link(&checked.league, &body)
                } else {
                    match poe_trade::query::trade::create_trade_request(
                        &preset.filters,
                        &preset.stats,
                    ) {
                        Ok(body) => self.client.search_link(&checked.league, &body),
                        Err(e) => {
                            tracing::warn!("cannot build the trade link: {}", e.0);
                            return;
                        }
                    }
                }
            }
        };
        open_url(&url);
    }

    fn on_market(&mut self, event: MarketEvent) {
        match event {
            MarketEvent::Leagues { list, selected } => {
                self.leagues = list;
                if selected.as_deref() != self.config.league_id() {
                    // `selectedId = …`: the configured league ended
                    tracing::info!(league = ?selected, "league changed");
                    self.config.set_league_id(selected.as_deref());
                    if let Err(e) = self.config.save() {
                        tracing::warn!("cannot save the configuration: {e}");
                    }
                }
            }
            MarketEvent::Prices(db) => self.prices = db,
        }
    }

    fn toggle_panel(&mut self, panel: Panel) {
        self.panel = (self.panel != Some(panel)).then_some(panel);
    }

    /// A league chosen in the list: saved, and the item shown is checked again in it.
    fn select_league(&mut self, id: &str) -> Task<Message> {
        self.panel = None;
        if self.config.league_id() == Some(id) {
            return Task::none();
        }
        self.config.set_league_id(Some(id));
        if let Err(e) = self.config.save() {
            tracing::warn!("cannot save the configuration: {e}");
        }
        self.prices = None;
        if let Some(market) = &self.market {
            market.select_league(id);
        }
        let Some(View::Item(checked)) = &self.view else {
            return Task::none();
        };
        let settings = self.config.price_check();
        match CheckedItem::new(checked.item.clone(), &settings, Some(id), self.locked) {
            Ok(checked) => {
                let search = checked.initial_search;
                self.view = Some(View::Item(Box::new(checked)));
                // results of the old league would no longer match
                self.search_seq.fetch_add(1, Ordering::Relaxed);
                if search {
                    return self.start_search();
                }
                Task::none()
            }
            Err(e) => {
                tracing::warn!("cannot check the item in {id}: {e:?}");
                Task::none()
            }
        }
    }

    fn view(&self, window: IcedId) -> Element<'_, Message> {
        if self.window != Some(window) {
            return column![].into();
        }
        let title = self.config.league_id().unwrap_or("rust-poe-trade");
        let rate = self.prices.as_ref().and_then(|db| db.xchg_rate());
        let body: Element<'_, Action> = match &self.view {
            Some(View::Item(checked)) => ui::checked_item::view(checked, self.prices.as_deref()),
            Some(View::Error(e)) => ui::error::view(e.title(), e.help(), Some(&e.raw_text)),
            Some(View::Message(m)) => ui::error::view("rust-poe-trade", m, None),
            None => column![].into(),
        };
        let mut content = column![ui::titlebar::view(title, rate)];
        match (self.panel, rate) {
            (Some(Panel::Rate), Some(rate)) => {
                content = content.push(ui::titlebar::rate_panel(rate));
            }
            (Some(Panel::Leagues), _) => {
                content = content.push(ui::titlebar::leagues_panel(
                    &self.leagues,
                    self.config.league_id(),
                ));
            }
            _ => {}
        }
        let content = content.push(body);
        let window = container(mouse_area(content).on_press(Action::ClickInside))
            .width(Length::Fill)
            .height(Length::Fill)
            .style(|_| container::background(ui::theme::WINDOW_BG));
        Element::from(window).map(Message::Ui)
    }

    #[allow(clippy::unused_self, reason = "iced's theme signature")]
    fn theme(&self, _window: IcedId) -> iced::Theme {
        ui::theme::theme()
    }

    /// Removes everything this application added to Hyprland.
    fn cleanup(&mut self) {
        self.poller = None;
        if let Err(e) = self.binds.remove_all() {
            tracing::warn!("cannot remove the binds: {e}");
        }
    }
}

/// Opens a page in the default browser.
fn open_url(url: &str) {
    if let Err(e) = std::process::Command::new("xdg-open").arg(url).spawn() {
        tracing::warn!("cannot open {url}: {e}");
    }
}

fn report_conflicts(conflicts: &[hypr::binds::Conflict]) {
    for conflict in conflicts {
        tracing::warn!("{conflict}");
    }
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("cannot start event sources: {0}")]
    Io(#[from] std::io::Error),
    #[error("user interface error: {0}")]
    Ui(#[from] iced_layershell::Error),
    #[error("invalid shortcut: {0}")]
    Shortcut(#[from] hypr::Error),
}

/// Runs the application until it is asked to stop.
pub fn run(config: Config, hypr: Hyprland) -> Result<(), Error> {
    let (events, inbox) = start_external_sources(&hypr)?;
    if let Some(path) = std::env::var_os("RPT_DEBUG_ITEM") {
        let text = std::fs::read_to_string(path)?;
        let _ = events.send(External::DebugItem(text));
    }
    let settings = config.price_check();
    let quick = settings
        .hotkey
        .as_deref()
        .map(|key| {
            hypr::shortcut_format::to_hyprland(&hypr::shortcut_format::hold_shortcut(
                &settings.hotkey_hold,
                key,
            ))
        })
        .transpose()?;
    let locked = settings
        .hotkey_locked
        .as_deref()
        .map(hypr::shortcut_format::to_hyprland)
        .transpose()?;
    let binds = Binds::new(hypr.clone(), quick, locked, &settings.hotkey_hold);
    let font_size = config.font_size();
    let client = Arc::new(TradeClient::new(settings.api_latency_seconds));

    let mut app = App {
        config,
        hypr: hypr.clone(),
        binds: Binds::new(hypr.clone(), None, None, ""),
        client,
        sessions: Sessions::default(),
        current: Arc::new(AtomicU64::new(0)),
        search_seq: Arc::new(AtomicU64::new(0)),
        window: None,
        view: None,
        game: None,
        poller: None,
        events,
        copying: false,
        released_at: None,
        inert: std::env::var_os("RPT_DEBUG_ITEM").is_some(),
        market: None,
        leagues: Vec::new(),
        prices: None,
        panel: None,
        locked: false,
    };
    // the game may already have the focus
    let active: Option<String> = hypr
        .json::<serde_json::Value>("activewindow")
        .ok()
        .and_then(|w| w.get("address")?.as_str().map(str::to_owned));
    let game_focused = app
        .refresh_game()
        .is_some_and(|g| Some(&g.address) == active.as_ref());
    tracing::info!(game = ?app.game, ?active, game_focused, "startup");
    app.binds = binds;
    app.set_game_focused(game_focused);
    let market_events = app.events.clone();
    app.market = Some(Market::start(
        app.config.league_id().map(str::to_owned),
        move |event| {
            let _ = market_events.send(External::Market(event));
        },
    ));

    let app = Mutex::new(Some(app));
    let result = daemon(
        move || app.lock().expect("app lock").take().expect("booted once"),
        || "rust-poe-trade".to_owned(),
        App::update,
        App::view,
    )
    .subscription(move |_| {
        Subscription::batch([
            Subscription::run_with(inbox.clone(), |inbox| external_stream(inbox.clone())),
            keyboard::listen().map(Message::Key),
        ])
    })
    .theme(App::theme)
    .settings(Settings {
        layer_settings: LayerShellSettings {
            start_mode: StartMode::Background,
            ..LayerShellSettings::default()
        },
        #[allow(clippy::cast_possible_truncation, reason = "font sizes are small")]
        default_text_size: iced::Pixels(font_size as f32),
        ..Settings::default()
    })
    .run();
    // the daemon also ends without SIGINT/SIGTERM (compositor gone): remove the binds anyway
    Binds::new(hypr, None, None, "").remove_all().ok();
    result?;
    Ok(())
}

/// Runs a search on a thread; its events reach `update` while the window is still this session's.
fn spawn_search(
    generation: u64,
    seq: u64,
    current: Arc<AtomicU64>,
    seqs: Arc<AtomicU64>,
    search: impl FnOnce(&mut dyn FnMut(SearchEvent) -> bool) + Send + 'static,
) -> Task<Message> {
    Task::run(
        iced::stream::channel(
            16,
            move |mut output: mpsc::Sender<SearchEvent>| async move {
                let (tx, mut rx) = mpsc::unbounded();
                std::thread::spawn(move || {
                    search(&mut |event| {
                        current.load(Ordering::Relaxed) == generation
                            && seqs.load(Ordering::Relaxed) == seq
                            && tx.unbounded_send(event).is_ok()
                    });
                });
                while let Some(event) = iced::futures::StreamExt::next(&mut rx).await {
                    if output.send(event).await.is_err() {
                        break;
                    }
                }
            },
        ),
        move |event| Message::Search {
            generation,
            seq,
            event,
        },
    )
}
