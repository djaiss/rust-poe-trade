//! Runtime binds that trigger the global shortcuts (`contracts/hyprland.md`, « Cycle de vie des
//! binds »).
//!
//! - The price check binds exist only while the game has the focus.
//! - The `hold-released` binds exist only while a quick price check is open.
//! - A bind the user already has is never touched: the conflict is reported and ours is skipped.
//! - Everything we added is removed on exit, and added again after `configreloaded`.

use crate::global_shortcuts::Shortcut;
use crate::ipc::lua_string;
use crate::{Hyprland, Result};
use serde::Deserialize;

/// A bind of `j/binds`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Bind {
    pub modmask: u32,
    pub key: String,
    #[serde(default)]
    pub release: bool,
    #[serde(default)]
    pub submap: String,
}

/// What the bind lifecycle needs from Hyprland.
pub trait Compositor {
    /// # Errors
    ///
    /// The compositor refused the snippet or is unreachable.
    fn eval(&self, lua: &str) -> Result<()>;
    /// # Errors
    ///
    /// The compositor is unreachable.
    fn binds(&self) -> Result<Vec<Bind>>;
}

impl Compositor for Hyprland {
    fn eval(&self, lua: &str) -> Result<()> {
        Hyprland::eval(self, lua)
    }
    fn binds(&self) -> Result<Vec<Bind>> {
        self.json("binds")
    }
}

/// One bind we may add: `key` in Hyprland form (`CTRL + D`, `Control_L`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BindSpec {
    pub key: String,
    pub shortcut: Shortcut,
    /// `{ release = true, non_consuming = true }`: fires on release, the game still gets the key.
    pub release: bool,
}

impl BindSpec {
    fn bind_lua(&self) -> String {
        let global = format!(
            "hl.dsp.global({})",
            lua_string(&self.shortcut.global_name())
        );
        if self.release {
            format!(
                "hl.bind({}, {global}, {{ release = true, non_consuming = true }})",
                lua_string(&self.key)
            )
        } else {
            format!("hl.bind({}, {global})", lua_string(&self.key))
        }
    }

    fn unbind_lua(&self) -> String {
        format!("hl.unbind({})", lua_string(&self.key))
    }

    /// `(modmask, key)` as `j/binds` reports it.
    fn mask_and_key(&self) -> (u32, &str) {
        let mut mask = 0;
        let mut parts: Vec<&str> = self.key.split('+').map(str::trim).collect();
        let key = parts.pop().unwrap_or_default();
        for m in parts {
            mask |= match m.to_ascii_uppercase().as_str() {
                "SHIFT" => 1,
                "CTRL" | "CONTROL" => 4,
                "ALT" => 8,
                "SUPER" | "WIN" | "LOGO" | "MOD4" => 64,
                _ => 0,
            };
        }
        (mask, key)
    }

    fn conflicts_with(&self, bind: &Bind) -> bool {
        let (mask, key) = self.mask_and_key();
        bind.submap.is_empty()
            && bind.modmask == mask
            && bind.release == self.release
            && bind.key.eq_ignore_ascii_case(key)
    }
}

/// A bind of the user that prevents ours.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Conflict {
    pub key: String,
    pub shortcut: Shortcut,
}

impl std::fmt::Display for Conflict {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "`{}` is already bound in Hyprland: {} is disabled",
            self.key,
            self.shortcut.id()
        )
    }
}

/// Release binds of a hold modifier of APT (`hotkeyHold`): `CTRL + Control_L`, because the
/// modifier is still down when its key is released (as `bindr = SUPER, SUPER_L` in Hyprland).
#[must_use]
pub fn modifier_keysyms(hold: &str) -> Vec<String> {
    let (modifier, base) = match hold {
        "Ctrl" => ("CTRL", "Control"),
        "Shift" => ("SHIFT", "Shift"),
        "Alt" => ("ALT", "Alt"),
        _ => return Vec::new(),
    };
    vec![
        format!("{modifier} + {base}_L"),
        format!("{modifier} + {base}_R"),
    ]
}

/// Adds and removes our binds.
#[derive(Debug)]
pub struct Binds<C: Compositor> {
    compositor: C,
    price_check: Vec<BindSpec>,
    hold_released: Vec<BindSpec>,
    /// Binds currently added by us.
    active: Vec<BindSpec>,
    game_focused: bool,
    holding: bool,
}

impl<C: Compositor> Binds<C> {
    /// `price_check` and `locked` are Hyprland keys (see [`crate::shortcut_format`]);
    /// `hold` is APT's `hotkeyHold` (`Ctrl`).
    pub fn new(
        compositor: C,
        price_check: Option<String>,
        locked: Option<String>,
        hold: &str,
    ) -> Self {
        let mut specs = Vec::new();
        if let Some(key) = price_check {
            specs.push(BindSpec {
                key,
                shortcut: Shortcut::PriceCheck,
                release: false,
            });
        }
        if let Some(key) = locked {
            specs.push(BindSpec {
                key,
                shortcut: Shortcut::PriceCheckLocked,
                release: false,
            });
        }
        let hold_released = modifier_keysyms(hold)
            .into_iter()
            .map(|key| BindSpec {
                key,
                shortcut: Shortcut::HoldReleased,
                release: true,
            })
            .collect();
        Self {
            compositor,
            price_check: specs,
            hold_released,
            active: Vec::new(),
            game_focused: false,
            holding: false,
        }
    }

    #[must_use]
    pub fn compositor(&self) -> &C {
        &self.compositor
    }

    /// Focus changed: the price check binds follow the game.
    ///
    /// # Errors
    ///
    /// The compositor is unreachable.
    pub fn set_game_focused(&mut self, focused: bool) -> Result<Vec<Conflict>> {
        self.game_focused = focused;
        self.sync()
    }

    /// A quick price check opened (`true`) or closed (`false`).
    ///
    /// # Errors
    ///
    /// The compositor is unreachable.
    pub fn set_holding(&mut self, holding: bool) -> Result<Vec<Conflict>> {
        self.holding = holding;
        self.sync()
    }

    /// `configreloaded`: Hyprland dropped every runtime bind.
    ///
    /// # Errors
    ///
    /// The compositor is unreachable.
    pub fn config_reloaded(&mut self) -> Result<Vec<Conflict>> {
        self.active.clear();
        self.sync()
    }

    /// Removes every bind we added (on exit).
    ///
    /// # Errors
    ///
    /// The last error met; the other binds are still removed.
    pub fn remove_all(&mut self) -> Result<()> {
        self.game_focused = false;
        self.holding = false;
        self.sync().map(drop)
    }

    fn wanted(&self) -> Vec<BindSpec> {
        let mut wanted = Vec::new();
        if self.game_focused {
            wanted.extend(self.price_check.iter().cloned());
        }
        if self.holding {
            wanted.extend(self.hold_released.iter().cloned());
        }
        wanted
    }

    fn sync(&mut self) -> Result<Vec<Conflict>> {
        let wanted = self.wanted();
        let mut result = Ok(());
        for spec in std::mem::take(&mut self.active) {
            if wanted.contains(&spec) {
                self.active.push(spec);
            } else if let Err(e) = self.compositor.eval(&spec.unbind_lua()) {
                tracing::warn!(key = %spec.key, error = %e, "could not remove a bind");
                result = Err(e);
            }
        }
        result?;

        let missing: Vec<BindSpec> = wanted
            .into_iter()
            .filter(|s| !self.active.contains(s))
            .collect();
        let mut conflicts = Vec::new();
        if missing.is_empty() {
            return Ok(conflicts);
        }
        let existing = self.compositor.binds()?;
        for spec in missing {
            if existing.iter().any(|b| spec.conflicts_with(b)) {
                conflicts.push(Conflict {
                    key: spec.key.clone(),
                    shortcut: spec.shortcut,
                });
                continue;
            }
            self.compositor.eval(&spec.bind_lua())?;
            self.active.push(spec);
        }
        Ok(conflicts)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    #[derive(Default)]
    struct Fake {
        user: Vec<Bind>,
        sent: RefCell<Vec<String>>,
    }

    impl Compositor for &Fake {
        fn eval(&self, lua: &str) -> Result<()> {
            self.sent.borrow_mut().push(lua.to_owned());
            Ok(())
        }
        fn binds(&self) -> Result<Vec<Bind>> {
            Ok(self.user.clone())
        }
    }

    fn binds(fake: &Fake) -> Binds<&Fake> {
        Binds::new(
            fake,
            Some("CTRL + D".into()),
            Some("CTRL + ALT + D".into()),
            "Ctrl",
        )
    }

    fn take(fake: &Fake) -> Vec<String> {
        std::mem::take(&mut *fake.sent.borrow_mut())
    }

    #[test]
    fn binds_follow_the_game_focus() {
        let fake = Fake::default();
        let mut b = binds(&fake);
        assert_eq!(b.set_game_focused(true).unwrap(), []);
        assert_eq!(
            take(&fake),
            [
                r#"hl.bind("CTRL + D", hl.dsp.global("rust-poe-trade:price-check"))"#,
                r#"hl.bind("CTRL + ALT + D", hl.dsp.global("rust-poe-trade:price-check-locked"))"#,
            ]
        );
        // focus moving around the game does not add twice
        b.set_game_focused(true).unwrap();
        assert_eq!(take(&fake), Vec::<String>::new());
        b.set_game_focused(false).unwrap();
        assert_eq!(
            take(&fake),
            [r#"hl.unbind("CTRL + D")"#, r#"hl.unbind("CTRL + ALT + D")"#]
        );
    }

    #[test]
    fn hold_released_binds() {
        let fake = Fake::default();
        let mut b = binds(&fake);
        b.set_holding(true).unwrap();
        assert_eq!(
            take(&fake),
            [
                r#"hl.bind("CTRL + Control_L", hl.dsp.global("rust-poe-trade:hold-released"), { release = true, non_consuming = true })"#,
                r#"hl.bind("CTRL + Control_R", hl.dsp.global("rust-poe-trade:hold-released"), { release = true, non_consuming = true })"#,
            ]
        );
        b.set_holding(false).unwrap();
        assert_eq!(
            take(&fake),
            [
                r#"hl.unbind("CTRL + Control_L")"#,
                r#"hl.unbind("CTRL + Control_R")"#
            ]
        );
    }

    #[test]
    fn never_overrides_a_user_bind() {
        let fake = Fake {
            user: vec![
                Bind {
                    modmask: 4,
                    key: "d".into(),
                    release: false,
                    submap: String::new(),
                },
                // SUPER + CTRL + D is another bind
                Bind {
                    modmask: 68,
                    key: "D".into(),
                    release: false,
                    submap: String::new(),
                },
            ],
            ..Fake::default()
        };
        let mut b = binds(&fake);
        let conflicts = b.set_game_focused(true).unwrap();
        assert_eq!(
            conflicts,
            [Conflict {
                key: "CTRL + D".into(),
                shortcut: Shortcut::PriceCheck
            }]
        );
        assert_eq!(take(&fake).len(), 1, "only the locked bind is added");
        b.remove_all().unwrap();
        assert_eq!(take(&fake), [r#"hl.unbind("CTRL + ALT + D")"#]);
    }

    #[test]
    fn rebinds_after_config_reload() {
        let fake = Fake::default();
        let mut b = binds(&fake);
        b.set_game_focused(true).unwrap();
        take(&fake);
        b.config_reloaded().unwrap();
        assert_eq!(take(&fake).len(), 2);
        b.remove_all().unwrap();
        assert_eq!(take(&fake).len(), 2);
        b.remove_all().unwrap();
        assert_eq!(take(&fake), Vec::<String>::new());
    }
}
