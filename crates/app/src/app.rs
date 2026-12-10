//! The iced program: no window at rest, layer-shell surfaces opened on demand.

use crate::config::Config;
use iced::futures::{SinkExt, channel::mpsc};
use iced::{Element, Subscription, Task, widget::text};
use iced_layershell::build_pattern::daemon;
use iced_layershell::settings::{LayerShellSettings, Settings, StartMode};
use iced_layershell::to_layer_message;
use std::sync::{Arc, Mutex};

/// Events coming from outside iced (Hyprland, signals), bridged into messages.
#[derive(Debug, Clone)]
pub enum External {
    Hyprland(hypr::Event),
    Shutdown,
}

#[to_layer_message(multi)]
#[derive(Debug, Clone)]
pub enum Message {
    External(External),
}

pub struct App {
    #[allow(dead_code, reason = "used by the price check")]
    config: Config,
    hypr: hypr::Hyprland,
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
fn start_external_sources(hypr: &hypr::Hyprland) -> std::io::Result<Inbox> {
    let (tx, rx) = std::sync::mpsc::channel();

    let events = tx.clone();
    if let Err(e) = hypr.listen(move |event| events.send(External::Hyprland(event)).is_ok()) {
        tracing::error!("cannot listen to Hyprland events: {e}");
    }

    let mut signals = signal_hook::iterator::Signals::new([
        signal_hook::consts::SIGINT,
        signal_hook::consts::SIGTERM,
    ])?;
    std::thread::Builder::new()
        .name("signals".into())
        .spawn(move || {
            if signals.forever().next().is_some() {
                let _ = tx.send(External::Shutdown);
            }
        })?;

    Ok(Inbox(Arc::new(Mutex::new(Some(rx)))))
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

impl App {
    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::External(External::Shutdown) => {
                tracing::info!("shutting down");
                self.cleanup();
                iced::exit()
            }
            Message::External(External::Hyprland(event)) => {
                tracing::debug!(?event, "Hyprland event");
                Task::none()
            }
            _ => Task::none(),
        }
    }

    #[allow(
        clippy::unused_self,
        reason = "iced's view signature; the price check window fills it"
    )]
    fn view(&self, _window: iced::window::Id) -> Element<'_, Message> {
        text("").into()
    }

    /// Removes everything this application added to Hyprland.
    fn cleanup(&self) {
        let _ = &self.hypr;
    }
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("cannot start event sources: {0}")]
    Io(#[from] std::io::Error),
    #[error("user interface error: {0}")]
    Ui(#[from] iced_layershell::Error),
}

/// Runs the application until it is asked to stop.
pub fn run(config: Config, hypr: hypr::Hyprland) -> Result<(), Error> {
    let inbox = start_external_sources(&hypr)?;
    let font_size = config.font_size();
    let app = Mutex::new(Some(App { config, hypr }));
    daemon(
        move || app.lock().expect("app lock").take().expect("booted once"),
        || "rust-poe-trade".to_owned(),
        App::update,
        App::view,
    )
    .subscription(move |_| {
        Subscription::run_with(inbox.clone(), |inbox| external_stream(inbox.clone()))
    })
    .settings(Settings {
        layer_settings: LayerShellSettings {
            start_mode: StartMode::Background,
            ..LayerShellSettings::default()
        },
        #[allow(clippy::cast_possible_truncation, reason = "font sizes are small")]
        default_text_size: iced::Pixels(font_size as f32),
        ..Settings::default()
    })
    .run()?;
    Ok(())
}
