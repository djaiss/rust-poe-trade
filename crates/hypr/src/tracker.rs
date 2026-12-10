//! Cursor tracking of the quick price check (research R2), port of APT's
//! `main/src/windowing/WidgetAreaTracker.ts`.
//!
//! Wayland gives the cursor position outside our surfaces only through the compositor: while a
//! quick (non-interactive) price check is open, `j/cursorpos` is polled every 16 ms. Whether the
//! hold key (Ctrl) is still down comes from the `hold-released` bind.

use crate::Hyprland;
use crate::ipc::CursorPos;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// Interval between two cursor reads.
pub const POLL_INTERVAL: Duration = Duration::from_millis(16);

/// A rectangle in global layout coordinates (logical pixels).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Rect {
    /// `isPointInsideRect` (borders excluded).
    #[must_use]
    pub fn contains(&self, p: CursorPos) -> bool {
        p.x > self.x && p.x < self.x + self.width && p.y > self.y && p.y < self.y + self.height
    }
}

/// What the window must do after a cursor move.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrackAction {
    /// The cursor left with the hold key released: close the quick price check
    /// (`hide-exclusive-widget`). Tracking ends.
    Close,
    /// The cursor entered the window with the hold key down: make it interactive
    /// (`assertOverlayActive`).
    Activate,
    /// The cursor left the interactive window: give the focus back to the game
    /// (`assertGameActive`). Tracking ends.
    FocusGame,
}

/// State of `WidgetAreaTracker` for one price check.
#[derive(Debug, Clone, PartialEq)]
pub struct AreaTracker {
    /// Cursor position when the price check opened.
    pub from: CursorPos,
    /// The price check window.
    pub area: Rect,
    /// 2.5 × `fontSize` in APT.
    pub close_threshold: f64,
    /// The hold key is still down.
    pub holding: bool,
    /// The window is interactive.
    pub interactive: bool,
}

impl AreaTracker {
    #[must_use]
    pub fn new(from: CursorPos, area: Rect, close_threshold: f64) -> Self {
        Self {
            from,
            area,
            close_threshold,
            holding: true,
            interactive: false,
        }
    }

    /// `handleMouseMove`. `None` when nothing changes.
    pub fn on_move(&mut self, p: CursorPos) -> Option<TrackAction> {
        if !self.interactive && !self.holding {
            let distance = (p.x - self.from.x).hypot(p.y - self.from.y);
            return (distance > self.close_threshold).then_some(TrackAction::Close);
        }
        if self.area.contains(p) {
            if self.interactive {
                return None;
            }
            self.interactive = true;
            return Some(TrackAction::Activate);
        }
        if self.interactive {
            self.interactive = false;
            return Some(TrackAction::FocusGame);
        }
        None
    }

    /// Whether tracking ends after `action`.
    #[must_use]
    pub fn ends(action: TrackAction) -> bool {
        matches!(action, TrackAction::Close | TrackAction::FocusGame)
    }
}

/// Stops a cursor poller when dropped or on [`CursorPoller::stop`].
#[derive(Debug)]
pub struct CursorPoller(Arc<AtomicBool>);

impl CursorPoller {
    /// Calls `on_pos` with the cursor position every [`POLL_INTERVAL`] on a dedicated thread,
    /// only when it moved, until `on_pos` returns `false` or the poller is stopped.
    ///
    /// # Errors
    ///
    /// The thread could not start.
    pub fn start(
        hypr: Hyprland,
        mut on_pos: impl FnMut(CursorPos) -> bool + Send + 'static,
    ) -> std::io::Result<Self> {
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = Arc::clone(&stop);
        std::thread::Builder::new()
            .name("cursor-poller".into())
            .spawn(move || {
                let mut last = None;
                while !stopped.load(Ordering::Relaxed) {
                    match hypr.cursor_pos() {
                        Ok(pos) if last != Some(pos) => {
                            last = Some(pos);
                            if !on_pos(pos) {
                                break;
                            }
                        }
                        Ok(_) => {}
                        Err(e) => {
                            tracing::warn!(error = %e, "cursor position");
                            break;
                        }
                    }
                    std::thread::sleep(POLL_INTERVAL);
                }
            })?;
        Ok(Self(stop))
    }

    pub fn stop(&self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

impl Drop for CursorPoller {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: f64, y: f64) -> CursorPos {
        CursorPos { x, y }
    }

    fn tracker() -> AreaTracker {
        // window on the left, 460 px wide; font size 16 → threshold 40
        AreaTracker::new(
            at(1000.0, 500.0),
            Rect {
                x: 0.0,
                y: 0.0,
                width: 460.0,
                height: 1440.0,
            },
            40.0,
        )
    }

    #[test]
    fn small_moves_after_release_keep_the_window() {
        let mut t = tracker();
        t.holding = false;
        assert_eq!(t.on_move(at(1030.0, 520.0)), None);
        assert_eq!(t.on_move(at(1100.0, 500.0)), Some(TrackAction::Close));
    }

    #[test]
    fn moving_while_holding_never_closes() {
        let mut t = tracker();
        assert_eq!(t.on_move(at(2000.0, 900.0)), None);
    }

    #[test]
    fn entering_while_holding_activates_then_leaving_refocuses_the_game() {
        let mut t = tracker();
        assert_eq!(t.on_move(at(300.0, 500.0)), Some(TrackAction::Activate));
        assert_eq!(t.on_move(at(310.0, 500.0)), None);
        // the key may be released inside: the window stays interactive
        t.holding = false;
        assert_eq!(t.on_move(at(320.0, 500.0)), None);
        let action = t.on_move(at(800.0, 500.0));
        assert_eq!(action, Some(TrackAction::FocusGame));
        assert!(AreaTracker::ends(TrackAction::FocusGame));
    }

    #[test]
    fn border_is_outside() {
        let r = tracker().area;
        assert!(!r.contains(at(460.0, 10.0)));
        assert!(r.contains(at(459.0, 10.0)));
    }
}
