//! Actions sent to the game (`contracts/hyprland.md`, « Actions envoyées au jeu »).
//!
//! One action per key press, as GGG's rules require: the item copy is a single
//! `send_shortcut` to the game window (spike T008: PoE under Proton receives it, the clipboard
//! holds the item 13 to 25 ms later).

use crate::ipc::lua_string;
use crate::{Hyprland, Result};

/// Copy modifiers: `CTRL` for the quick price check, `CTRL ALT` in locked mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CopyMode {
    Quick,
    Locked,
}

impl CopyMode {
    #[must_use]
    pub fn mods(self) -> &'static str {
        match self {
            Self::Quick => "CTRL",
            Self::Locked => "CTRL ALT",
        }
    }
}

/// `hl.dsp.send_shortcut(…)` sending `mods + C` to the windows of class `game_class`.
#[must_use]
pub fn copy_item_dispatcher(mode: CopyMode, game_class: &str) -> String {
    format!(
        "hl.dsp.send_shortcut({{ mods = {}, key = \"C\", window = {} }})",
        lua_string(mode.mods()),
        lua_string(&format!("class:{game_class}"))
    )
}

/// `hl.dsp.focus(…)` on the window at `address` (`0x…`).
#[must_use]
pub fn focus_dispatcher(address: &str) -> String {
    format!(
        "hl.dsp.focus({{ window = {} }})",
        lua_string(&format!("address:{address}"))
    )
}

impl Hyprland {
    /// Asks the game to copy the item under the cursor.
    ///
    /// # Errors
    ///
    /// Hyprland refused the dispatcher.
    pub fn copy_item(&self, mode: CopyMode, game_class: &str) -> Result<()> {
        self.dispatch(&copy_item_dispatcher(mode, game_class))
    }

    /// Gives the focus back to the game window.
    ///
    /// # Errors
    ///
    /// Hyprland refused the dispatcher.
    pub fn focus_window(&self, address: &str) -> Result<()> {
        self.dispatch(&focus_dispatcher(address))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dispatchers() {
        assert_eq!(
            copy_item_dispatcher(CopyMode::Quick, "steam_app_238960"),
            r#"hl.dsp.send_shortcut({ mods = "CTRL", key = "C", window = "class:steam_app_238960" })"#
        );
        assert_eq!(
            copy_item_dispatcher(CopyMode::Locked, "steam_app_238960"),
            r#"hl.dsp.send_shortcut({ mods = "CTRL ALT", key = "C", window = "class:steam_app_238960" })"#
        );
        assert_eq!(
            focus_dispatcher("0x5632"),
            r#"hl.dsp.focus({ window = "address:0x5632" })"#
        );
    }
}
