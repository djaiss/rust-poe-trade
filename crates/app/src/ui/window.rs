//! The layer-shell surface of the price check (research R5, spike T009).
//!
//! On the `overlay` layer, on the game's monitor (never the active one), over the full height of
//! the game, next to the game panel on the item's side. Keyboard: `none` while quick, then
//! `on_demand` once interactive.

use crate::session::{Placement, Side};
use hypr::GameWindow;
use hypr::ipc::Monitor;
use iced_layershell::reexport::{
    Anchor, KeyboardInteractivity, Layer, NewLayerShellSettings, OutputOption,
};

/// Namespace of our surfaces (`hyprctl layers`).
pub const NAMESPACE: &str = "rust-poe-trade";

/// Margins `(top, right, bottom, left)` and size of the window on `monitor`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Geometry {
    pub anchor_left: bool,
    pub margin: (i32, i32, i32, i32),
    pub width: u32,
}

#[allow(clippy::cast_possible_truncation, reason = "screen coordinates")]
fn px(v: f64) -> i32 {
    v.round() as i32
}

/// Where the surface goes on the monitor of the game.
#[must_use]
pub fn geometry(placement: &Placement, game: &GameWindow, monitor: &Monitor) -> Geometry {
    let scale = if monitor.scale > 0.0 {
        monitor.scale
    } else {
        1.0
    };
    let mon_w = f64::from(monitor.width) / scale;
    let mon_h = f64::from(monitor.height) / scale;
    let (mx, my) = (f64::from(monitor.x), f64::from(monitor.y));
    let area = placement.area;
    let top = f64::from(game.y) - my;
    let bottom = my + mon_h - f64::from(game.y + game.height);
    let (left, right) = match placement.side {
        Side::Stash => (area.x - mx, 0.0),
        Side::Inventory => (0.0, mx + mon_w - (area.x + area.width)),
    };
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a window width"
    )]
    let width = area.width.round().max(1.0) as u32;
    Geometry {
        anchor_left: placement.side == Side::Stash,
        margin: (
            px(top.max(0.0)),
            px(right.max(0.0)),
            px(bottom.max(0.0)),
            px(left.max(0.0)),
        ),
        width,
    }
}

/// Settings of a new price check surface.
#[must_use]
pub fn settings(geometry: Geometry, monitor: &str, interactive: bool) -> NewLayerShellSettings {
    let side = if geometry.anchor_left {
        Anchor::Left
    } else {
        Anchor::Right
    };
    NewLayerShellSettings {
        size: Some((geometry.width, 0)),
        layer: Layer::Overlay,
        anchor: Anchor::Top | Anchor::Bottom | side,
        exclusive_zone: Some(-1),
        margin: Some(geometry.margin),
        keyboard_interactivity: keyboard(interactive),
        output_option: OutputOption::OutputName(monitor.to_owned()),
        events_transparent: false,
        namespace: Some(NAMESPACE.to_owned()),
    }
}

#[must_use]
pub fn keyboard(interactive: bool) -> KeyboardInteractivity {
    if interactive {
        KeyboardInteractivity::OnDemand
    } else {
        KeyboardInteractivity::None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::place;
    use hypr::ipc::CursorPos;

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

    fn monitor() -> Monitor {
        Monitor {
            id: 1,
            name: "HDMI-A-1".into(),
            x: 2560,
            y: 0,
            width: 2560,
            height: 1440,
            scale: 1.0,
        }
    }

    #[test]
    fn stash_side_is_after_the_panel() {
        let p = place(
            &game(),
            CursorPos {
                x: 2700.0,
                y: 500.0,
            },
            16.0,
        );
        let g = geometry(&p, &game(), &monitor());
        assert!(g.anchor_left);
        assert_eq!(g.margin, (0, 0, 0, 887));
        assert_eq!(g.width, 460);
    }

    #[test]
    fn inventory_side_is_before_the_panel() {
        let p = place(
            &game(),
            CursorPos {
                x: 4800.0,
                y: 500.0,
            },
            16.0,
        );
        let g = geometry(&p, &game(), &monitor());
        assert!(!g.anchor_left);
        assert_eq!(g.margin, (0, 887, 0, 0));
    }

    #[test]
    fn scaled_monitor_uses_logical_pixels() {
        let mut m = monitor();
        m.width = 5120;
        m.height = 2880;
        m.scale = 2.0;
        let p = place(
            &game(),
            CursorPos {
                x: 4800.0,
                y: 500.0,
            },
            16.0,
        );
        assert_eq!(geometry(&p, &game(), &m).margin.1, 887);
    }
}
