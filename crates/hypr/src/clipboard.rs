//! Reading the copied item through `wlr-data-control` (research R4), port of APT's
//! `HostClipboard.readItemText` (`main/src/shortcuts/HostClipboard.ts`).
//!
//! As APT does on Linux, a unique marker is put in the clipboard before the copy (Proton 10+ bug,
//! APT issue 1846, and copying the same item twice must still be seen as a change), then the
//! clipboard is read until it holds an item, for 500 ms at most. The previous content is not
//! restored (`restoreClipboard` is off, see the spec).

use crate::{Error, Result};
use std::io::Read;
use std::time::{Duration, Instant};
use wl_clipboard_rs::{copy, paste};

/// `POLL_LIMIT` of APT.
pub const POLL_LIMIT: Duration = Duration::from_millis(500);
/// APT polls every 48 ms; the game fills the clipboard 13 to 25 ms after the copy (spike T008).
const POLL_DELAY: Duration = Duration::from_millis(5);
/// Time allowed for the compositor to publish the marker.
const MARKER_LIMIT: Duration = Duration::from_millis(100);

/// First lines of an item in each game language (`LANGUAGE_DETECTOR` of APT).
const FIRST_LINES: [&str; 10] = [
    "Item Class: ",
    "Класс предмета: ",
    "Classe d'objet: ",
    "Gegenstandsklasse: ",
    "Classe do Item: ",
    "Clase de objeto: ",
    "ชนิดไอเทม: ",
    "아이템 종류: ",
    "物品種類: ",
    "物品类别: ",
];

/// `isPoeItem`.
#[must_use]
pub fn is_poe_item(text: &str) -> bool {
    FIRST_LINES.iter().any(|line| text.starts_with(line))
}

/// What the clipboard reader needs, so the polling logic can be tested.
pub trait Clipboard {
    /// The text in the clipboard (empty when there is none).
    ///
    /// # Errors
    ///
    /// The compositor is unreachable.
    fn read(&self) -> Result<String>;
    /// Puts `text` in the clipboard.
    ///
    /// # Errors
    ///
    /// The compositor is unreachable.
    fn write(&self, text: &str) -> Result<()>;
}

/// The Wayland clipboard.
#[derive(Debug, Default, Clone, Copy)]
pub struct WaylandClipboard;

fn wayland(e: impl std::fmt::Display) -> Error {
    Error::Wayland(e.to_string())
}

impl Clipboard for WaylandClipboard {
    fn read(&self) -> Result<String> {
        match paste::get_contents(
            paste::ClipboardType::Regular,
            paste::Seat::Unspecified,
            paste::MimeType::Text,
        ) {
            Ok((mut pipe, _)) => {
                let mut bytes = Vec::new();
                pipe.read_to_end(&mut bytes)?;
                Ok(String::from_utf8_lossy(&bytes).into_owned())
            }
            Err(
                paste::Error::ClipboardEmpty | paste::Error::NoMimeType | paste::Error::NoSeats,
            ) => Ok(String::new()),
            Err(e) => Err(wayland(e)),
        }
    }

    fn write(&self, text: &str) -> Result<()> {
        let mut options = copy::Options::new();
        options
            .foreground(true)
            // keeps the marker out of clipboard managers' history
            .sensitive(true);
        let prepared = options
            .prepare_copy(
                copy::Source::Bytes(text.as_bytes().into()),
                copy::MimeType::Text,
            )
            .map_err(wayland)?;
        // serves the marker until another client (the game) takes the clipboard over
        std::thread::Builder::new()
            .name("clipboard-marker".into())
            .spawn(move || {
                if let Err(e) = prepared.serve() {
                    tracing::debug!(error = %e, "clipboard marker");
                }
            })?;
        Ok(())
    }
}

/// `readItemText`: clears the clipboard with a marker, runs `copy` (the `send_shortcut` to the
/// game), then waits for the item text.
///
/// # Errors
///
/// [`Error::ClipboardTimeout`](crate::Error::ClipboardTimeout) when no item arrived, or the errors of `copy` and the clipboard.
pub fn read_item_text(
    clipboard: &impl Clipboard,
    copy: impl FnOnce() -> Result<()>,
    marker_id: u128,
) -> Result<String> {
    let marker = format!("__RPT_FORCE_EMPTY_{marker_id}");
    clipboard.write(&marker)?;
    let start = Instant::now();
    while clipboard.read()? != marker {
        if start.elapsed() > MARKER_LIMIT {
            tracing::warn!("the clipboard marker was not published in time");
            break;
        }
        std::thread::sleep(Duration::from_millis(1));
    }

    copy()?;
    let start = Instant::now();
    loop {
        std::thread::sleep(POLL_DELAY);
        let text = clipboard.read()?;
        if is_poe_item(&text) {
            tracing::debug!(elapsed = ?start.elapsed(), "item text read");
            return Ok(text);
        }
        if start.elapsed() >= POLL_LIMIT {
            tracing::warn!("No item text found.");
            return Err(Error::ClipboardTimeout);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    /// A clipboard the "game" fills `delay` after the copy.
    struct Fake {
        content: Mutex<String>,
        item: Option<(&'static str, Duration)>,
        copied_at: Mutex<Option<Instant>>,
    }

    impl Fake {
        fn new(before: &str, item: Option<(&'static str, Duration)>) -> Self {
            Self {
                content: Mutex::new(before.to_owned()),
                item,
                copied_at: Mutex::new(None),
            }
        }
        #[allow(
            clippy::unnecessary_wraps,
            reason = "the signature of the copy callback"
        )]
        fn copy(&self) -> Result<()> {
            *self.copied_at.lock().unwrap() = Some(Instant::now());
            Ok(())
        }
    }

    impl Clipboard for Fake {
        fn read(&self) -> Result<String> {
            if let (Some((text, delay)), Some(at)) = (self.item, *self.copied_at.lock().unwrap())
                && at.elapsed() >= delay
            {
                return Ok(text.to_owned());
            }
            Ok(self.content.lock().unwrap().clone())
        }
        fn write(&self, text: &str) -> Result<()> {
            text.clone_into(&mut self.content.lock().unwrap());
            Ok(())
        }
    }

    const ITEM: &str = "Item Class: Rings\nRarity: Rare\n";

    #[test]
    fn detects_items_in_every_language() {
        assert!(is_poe_item(ITEM));
        assert!(is_poe_item("Classe d'objet: Anneaux"));
        assert!(!is_poe_item("hunter2"));
    }

    #[test]
    fn reads_the_copied_item() {
        let fake = Fake::new("", Some((ITEM, Duration::from_millis(20))));
        let text = read_item_text(&fake, || fake.copy(), 1).unwrap();
        assert_eq!(text, ITEM);
    }

    #[test]
    fn the_same_item_twice_is_still_a_new_copy() {
        // the clipboard already holds the item: without the marker it would be read at once,
        // even if the game copied nothing
        let fake = Fake::new(ITEM, None);
        let err = read_item_text(&fake, || fake.copy(), 1).unwrap_err();
        assert!(matches!(err, Error::ClipboardTimeout));
    }

    #[test]
    fn times_out_after_500_ms() {
        let fake = Fake::new("", None);
        let start = Instant::now();
        assert!(read_item_text(&fake, || fake.copy(), 1).is_err());
        let elapsed = start.elapsed();
        assert!(
            elapsed >= POLL_LIMIT && elapsed < POLL_LIMIT * 2,
            "{elapsed:?}"
        );
    }
}
