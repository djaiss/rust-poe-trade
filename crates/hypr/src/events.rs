//! Event socket (`.socket2.sock`) of Hyprland.

use crate::{Hyprland, Result};
use std::io::{BufRead, BufReader};
use std::os::unix::net::UnixStream;

/// Events the application reacts to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    /// Focus moved to the window at `address` (`0x…`), or to no window.
    ActiveWindow { address: Option<String> },
    /// The window at `address` (`0x…`) was closed.
    CloseWindow { address: String },
    /// The configuration was reloaded: binds added at runtime are gone.
    ConfigReloaded,
}

/// Parses one line of the event socket (`name>>data`).
#[must_use]
pub fn parse(line: &str) -> Option<Event> {
    let (name, data) = line.split_once(">>")?;
    match name {
        "activewindowv2" => Some(Event::ActiveWindow {
            address: (!data.is_empty() && data != ",").then(|| format!("0x{data}")),
        }),
        "closewindow" => Some(Event::CloseWindow {
            address: format!("0x{data}"),
        }),
        "configreloaded" => Some(Event::ConfigReloaded),
        _ => None,
    }
}

impl Hyprland {
    /// Listens to the event socket on a dedicated thread and calls `on_event` for each event.
    /// The thread ends when the socket closes or `on_event` returns `false`.
    pub fn listen(&self, mut on_event: impl FnMut(Event) -> bool + Send + 'static) -> Result<()> {
        let stream = UnixStream::connect(self.event_socket())?;
        std::thread::Builder::new()
            .name("hypr-events".into())
            .spawn(move || {
                for line in BufReader::new(stream).lines() {
                    let Ok(line) = line else { break };
                    tracing::trace!(%line, "Hyprland event line");
                    if let Some(event) = parse(&line)
                        && !on_event(event)
                    {
                        break;
                    }
                }
                tracing::debug!("Hyprland event listener stopped");
            })?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_events() {
        assert_eq!(
            parse("activewindowv2>>5632335f7fe0"),
            Some(Event::ActiveWindow {
                address: Some("0x5632335f7fe0".into())
            })
        );
        assert_eq!(
            parse("activewindowv2>>"),
            Some(Event::ActiveWindow { address: None })
        );
        assert_eq!(
            parse("closewindow>>abc"),
            Some(Event::CloseWindow {
                address: "0xabc".into()
            })
        );
        assert_eq!(parse("configreloaded>>"), Some(Event::ConfigReloaded));
        assert_eq!(parse("workspace>>2"), None);
        assert_eq!(parse("garbage"), None);
    }
}
