//! Transitions of `PriceCheckSession` (data-model.md) and the 2.5 × `fontSize` threshold.

use hypr::GameWindow;
use hypr::ipc::CursorPos;
use rust_poe_trade::session::{Effect, Input, Mode, Sessions, Side, place};

const FONT: f64 = 16.0;

fn game() -> GameWindow {
    GameWindow {
        address: "0x1".into(),
        x: 2560,
        y: 0,
        width: 2560,
        height: 1440,
        monitor: Some("HDMI-A-1".into()),
    }
}

fn at(x: f64, y: f64) -> CursorPos {
    CursorPos { x, y }
}

/// An item in the stash (left half of the game).
fn stash_item() -> CursorPos {
    at(2560.0 + 300.0, 600.0)
}

#[test]
fn placement_follows_the_item_side() {
    let panel = 1440.0 * 986.0 / 1600.0;
    let left = place(&game(), stash_item(), FONT);
    assert_eq!(left.side, Side::Stash);
    assert_eq!(left.area.x, 2560.0 + panel);
    assert_eq!(left.area.width, 460.0);
    assert_eq!(left.area.height, 1440.0);

    let right = place(&game(), at(2560.0 + 2200.0, 600.0), FONT);
    assert_eq!(right.side, Side::Inventory);
    assert_eq!(right.area.x, 5120.0 - panel - 460.0);
}

#[test]
fn quick_closes_when_released_and_moved_beyond_the_threshold() {
    let mut s = Sessions::default();
    let origin = stash_item();
    let opened = s.open(Mode::Quick, origin, &game(), FONT);
    assert!(opened.tracking() && !opened.interactive && opened.wants_hold_released());

    // moving with Ctrl held never closes
    assert_eq!(
        s.handle(Input::Cursor(at(origin.x + 200.0, origin.y))),
        Effect::None
    );
    assert_eq!(s.handle(Input::HoldReleased), Effect::None);
    assert!(!s.current().unwrap().wants_hold_released());
    // 2.5 × 16 = 40 px
    assert_eq!(
        s.handle(Input::Cursor(at(origin.x + 39.0, origin.y))),
        Effect::None
    );
    assert_eq!(
        s.handle(Input::Cursor(at(origin.x + 41.0, origin.y))),
        Effect::Close { focus_game: false }
    );
    assert!(s.current().is_none());
}

#[test]
fn quick_becomes_interactive_when_entered_with_ctrl_held() {
    let mut s = Sessions::default();
    let area = s
        .open(Mode::Quick, stash_item(), &game(), FONT)
        .placement
        .area;
    let inside = at(area.x + 10.0, 700.0);
    assert_eq!(s.handle(Input::Cursor(inside)), Effect::MakeInteractive);
    let session = s.current().unwrap();
    assert!(session.interactive && session.tracking());
    // leaving the window gives the focus back to the game, as APT
    assert_eq!(
        s.handle(Input::Cursor(at(area.x + area.width + 50.0, 700.0))),
        Effect::Close { focus_game: true }
    );
    s.open(Mode::Quick, stash_item(), &game(), FONT);
    assert_eq!(s.handle(Input::Cursor(inside)), Effect::MakeInteractive);
    // interactive: Escape closes and gives the focus back
    assert_eq!(
        s.handle(Input::CloseKey),
        Effect::Close { focus_game: true }
    );
}

#[test]
fn a_click_makes_quick_interactive() {
    let mut s = Sessions::default();
    s.open(Mode::Quick, stash_item(), &game(), FONT);
    s.handle(Input::HoldReleased);
    assert_eq!(s.handle(Input::ClickInside), Effect::MakeInteractive);
    assert!(!s.current().unwrap().tracking(), "a click ends tracking");
    assert_eq!(s.handle(Input::ClickInside), Effect::None);
    // clicking the game closes an interactive window
    assert_eq!(
        s.handle(Input::GameFocused),
        Effect::Close { focus_game: false }
    );
}

#[test]
fn locked_is_interactive_and_untracked() {
    let mut s = Sessions::default();
    let session = s.open(Mode::Locked, stash_item(), &game(), FONT);
    assert!(session.interactive && !session.tracking() && !session.wants_hold_released());
    assert_eq!(s.handle(Input::Cursor(at(0.0, 0.0))), Effect::None);
    assert_eq!(
        s.handle(Input::CloseButton),
        Effect::Close { focus_game: true }
    );
}

#[test]
fn quick_ignores_the_game_focus_but_not_other_apps() {
    let mut s = Sessions::default();
    s.open(Mode::Quick, stash_item(), &game(), FONT);
    assert_eq!(s.handle(Input::GameFocused), Effect::None);
    assert_eq!(
        s.handle(Input::OtherFocused),
        Effect::Close { focus_game: false }
    );
    assert_eq!(
        s.handle(Input::OtherFocused),
        Effect::None,
        "already closed"
    );
}

#[test]
fn a_new_price_check_cancels_the_previous_search() {
    let mut s = Sessions::default();
    let first = s.open(Mode::Quick, stash_item(), &game(), FONT).generation;
    let second = s.open(Mode::Locked, stash_item(), &game(), FONT).generation;
    assert!(!s.is_current(first));
    assert!(s.is_current(second));
    s.handle(Input::CloseKey);
    assert!(!s.is_current(second));
}
