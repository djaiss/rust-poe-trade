//! State of the price check window (data-model.md `PriceCheckSession`), from APT's
//! `PriceCheckWindow.vue` (placement, `track-area`) and `WidgetAreaTracker.ts` (transitions).
//!
//! ```text
//! Closed --Ctrl+D--> Quick(non interactive)
//! Closed --Ctrl+Alt+D--> Locked(interactive)
//! Quick --cursor in the area && Ctrl held | click in the window--> Quick(interactive)
//! Quick(non interactive) --Ctrl released && distance > threshold--> Closed
//! Quick(interactive) --cursor out of the area--> Closed (focus back to the game)
//! Locked | Quick(interactive) --Escape | Ctrl+W | click on the game--> Closed (focus back)
//! * --the game loses the focus to another application--> Closed
//! ```
//!
//! Pure logic: the caller feeds [`Input`]s and applies the returned [`Effect`].

use hypr::GameWindow;
use hypr::ipc::CursorPos;
use hypr::tracker::{AreaTracker, Rect, TrackAction};

/// Width of the window: `28.75rem`.
pub const WIDTH_EM: f64 = 28.75;
/// Distance the cursor may move with Ctrl released before the window closes: `2.5rem`.
pub const CLOSE_THRESHOLD_EM: f64 = 2.5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// `Ctrl + D`: closes when the cursor leaves.
    Quick,
    /// `Ctrl + Alt + D`: interactive at once (`focusOverlay`).
    Locked,
}

/// Where the item was (`clickPosition`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    /// Left half of the game: the window opens on the left, after the stash panel.
    Stash,
    /// Right half: the window opens on the right, before the inventory panel.
    Inventory,
}

/// Where the window goes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placement {
    pub side: Side,
    /// The window, in global layout coordinates.
    pub area: Rect,
    /// Gap between the game's edge on `side` and the window: the game panel width.
    pub panel_offset: f64,
}

/// Placement of `PriceCheckWindow.vue`.
#[must_use]
pub fn place(game: &GameWindow, cursor: CursorPos, font_size: f64) -> Placement {
    let width = WIDTH_EM * font_size;
    let panel = game.panel_width();
    let side = if game.is_inventory_side(cursor.x) {
        Side::Inventory
    } else {
        Side::Stash
    };
    let x = match side {
        Side::Inventory => f64::from(game.x + game.width) - panel - width,
        Side::Stash => f64::from(game.x) + panel,
    };
    Placement {
        side,
        area: Rect {
            x,
            y: f64::from(game.y),
            width,
            height: f64::from(game.height),
        },
        panel_offset: panel,
    }
}

/// What happens to the open window.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Input {
    /// New cursor position (polled while the window is quick and tracked).
    Cursor(CursorPos),
    /// The `hold-released` bind fired.
    HoldReleased,
    /// A click in the window.
    ClickInside,
    /// Escape or `Ctrl + W` in the window.
    CloseKey,
    /// The title bar close button.
    CloseButton,
    /// The game got the focus back (click on the game).
    GameFocused,
    /// Another application got the focus.
    OtherFocused,
}

/// What the caller must do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effect {
    /// Nothing changes.
    None,
    /// Give the window the keyboard (`on_demand`) and stop tracking the cursor.
    MakeInteractive,
    /// Destroy the window; give the focus back to the game when `focus_game`.
    Close { focus_game: bool },
}

/// An open price check window.
#[derive(Debug, Clone, PartialEq)]
pub struct Session {
    pub mode: Mode,
    pub interactive: bool,
    pub hold_released: bool,
    pub origin: CursorPos,
    pub placement: Placement,
    /// Identifies the search started for this window; results of older ones are dropped.
    pub generation: u64,
    tracker: Option<AreaTracker>,
}

impl Session {
    /// Whether the cursor must be polled: a quick window until a click in it.
    #[must_use]
    pub fn tracking(&self) -> bool {
        self.tracker.is_some()
    }

    /// Whether the `hold-released` bind is needed.
    #[must_use]
    pub fn wants_hold_released(&self) -> bool {
        self.mode == Mode::Quick && !self.hold_released && self.tracker.is_some()
    }

    #[must_use]
    pub fn handle(&mut self, input: Input) -> Effect {
        match input {
            Input::Cursor(pos) => {
                let Some(tracker) = &mut self.tracker else {
                    return Effect::None;
                };
                match tracker.on_move(pos) {
                    None => Effect::None,
                    Some(TrackAction::Activate) => {
                        // still tracked: leaving the window gives the focus back to the game
                        self.interactive = true;
                        Effect::MakeInteractive
                    }
                    Some(TrackAction::Close) => Effect::Close { focus_game: false },
                    Some(TrackAction::FocusGame) => Effect::Close { focus_game: true },
                }
            }
            Input::HoldReleased => {
                self.hold_released = true;
                if let Some(tracker) = &mut self.tracker {
                    tracker.holding = false;
                }
                Effect::None
            }
            Input::ClickInside => {
                // `handleMouseDown`: tracking ends, the window stays until closed
                self.tracker = None;
                if self.interactive {
                    Effect::None
                } else {
                    self.interactive = true;
                    Effect::MakeInteractive
                }
            }
            Input::CloseKey | Input::CloseButton => Effect::Close { focus_game: true },
            Input::GameFocused => {
                if self.interactive {
                    Effect::Close { focus_game: false }
                } else {
                    // a quick window lives over the focused game
                    Effect::None
                }
            }
            Input::OtherFocused => Effect::Close { focus_game: false },
        }
    }
}

/// The window slot: at most one price check, a new one replacing the previous.
#[derive(Debug, Default)]
pub struct Sessions {
    generation: u64,
    current: Option<Session>,
}

impl Sessions {
    /// Opens a window for a shortcut press, replacing (and cancelling) any previous one.
    pub fn open(
        &mut self,
        mode: Mode,
        origin: CursorPos,
        game: &GameWindow,
        font_size: f64,
    ) -> &Session {
        self.generation += 1;
        let placement = place(game, origin, font_size);
        let tracker = (mode == Mode::Quick)
            .then(|| AreaTracker::new(origin, placement.area, CLOSE_THRESHOLD_EM * font_size));
        self.current.insert(Session {
            mode,
            interactive: mode == Mode::Locked,
            hold_released: false,
            origin,
            placement,
            generation: self.generation,
            tracker,
        })
    }

    #[must_use]
    pub fn current(&self) -> Option<&Session> {
        self.current.as_ref()
    }

    /// Feeds `input` to the open window; closes it when the effect says so.
    pub fn handle(&mut self, input: Input) -> Effect {
        let Some(session) = &mut self.current else {
            return Effect::None;
        };
        let effect = session.handle(input);
        if let Effect::Close { .. } = effect {
            self.current = None;
        }
        effect
    }

    /// Whether a search result of `generation` still belongs to the open window.
    #[must_use]
    pub fn is_current(&self, generation: u64) -> bool {
        self.current
            .as_ref()
            .is_some_and(|s| s.generation == generation)
    }
}
