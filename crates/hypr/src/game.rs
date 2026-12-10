//! The game window and the geometry the price check window depends on.

use crate::ipc::{Client, Monitor};

/// Default window class of Path of Exile under Steam/Proton.
pub const DEFAULT_GAME_CLASS: &str = "steam_app_238960";

/// The game window, in global layout coordinates (logical pixels).
#[derive(Debug, Clone, PartialEq)]
pub struct GameWindow {
    pub address: String,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    /// Name of the monitor the game is on.
    pub monitor: Option<String>,
}

impl GameWindow {
    /// Finds the game among `clients` by its window class.
    #[must_use]
    pub fn find(clients: &[Client], monitors: &[Monitor], class: &str) -> Option<Self> {
        let client = clients.iter().find(|c| c.class == class)?;
        Some(Self {
            address: client.address.clone(),
            x: client.at[0],
            y: client.at[1],
            width: client.size[0],
            height: client.size[1],
            monitor: monitors
                .iter()
                .find(|m| m.id == client.monitor)
                .map(|m| m.name.clone()),
        })
    }

    /// Width of the game's side panel (inventory or stash): the panel is 986 px wide when the
    /// game is 1600 px high (`poePanelWidth` in APT's `OverlayWindow.vue`).
    #[must_use]
    pub fn panel_width(&self) -> f64 {
        f64::from(self.height) * 986.0 / 1600.0
    }

    /// Whether `x` (global) is in the right half of the game, where the inventory is.
    #[must_use]
    pub fn is_inventory_side(&self, x: f64) -> bool {
        x - f64::from(self.x) > f64::from(self.width) / 2.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn client(class: &str) -> Client {
        Client {
            address: "0x1".into(),
            class: class.into(),
            at: [2560, 0],
            size: [2560, 1440],
            monitor: 1,
            pid: 1,
            xwayland: true,
            fullscreen: 2,
        }
    }

    fn monitor() -> Monitor {
        Monitor {
            id: 1,
            name: "DP-1".into(),
            x: 2560,
            y: 0,
            width: 5120,
            height: 2880,
            scale: 2.0,
        }
    }

    #[test]
    fn finds_game_and_panel_width() {
        let game = GameWindow::find(
            &[client("firefox"), client(DEFAULT_GAME_CLASS)],
            &[monitor()],
            DEFAULT_GAME_CLASS,
        )
        .unwrap();
        assert_eq!(game.monitor.as_deref(), Some("DP-1"));
        assert!((game.panel_width() - 887.4).abs() < 1e-9);
        assert!(game.is_inventory_side(2560.0 + 2000.0));
        assert!(!game.is_inventory_side(2560.0 + 100.0));
    }

    #[test]
    fn no_game() {
        assert!(GameWindow::find(&[client("firefox")], &[], DEFAULT_GAME_CLASS).is_none());
    }
}
