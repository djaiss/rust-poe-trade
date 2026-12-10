//! Global shortcuts through `hyprland_global_shortcuts_manager_v1` (research R1, spike T008).
//!
//! The application registers `rust-poe-trade:<id>` shortcuts; Hyprland binds trigger them with
//! `hl.dsp.global("rust-poe-trade:<id>")` (see [`crate::binds`]).

use crate::{Error, Result};
use std::time::Duration;
use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::wl_registry;
use wayland_client::{Connection, Dispatch, QueueHandle};

#[allow(
    unsafe_code,
    dead_code,
    non_camel_case_types,
    non_upper_case_globals,
    unused_imports,
    unused_qualifications,
    clippy::all,
    clippy::pedantic,
    missing_docs
)]
mod protocol {
    use wayland_client;
    use wayland_client::protocol::*;
    pub mod __interfaces {
        use wayland_client::protocol::__interfaces::*;
        wayland_scanner::generate_interfaces!("protocols/hyprland-global-shortcuts-v1.xml");
    }
    use self::__interfaces::*;
    wayland_scanner::generate_client_code!("protocols/hyprland-global-shortcuts-v1.xml");
}

use protocol::hyprland_global_shortcut_v1::{self, HyprlandGlobalShortcutV1};
use protocol::hyprland_global_shortcuts_manager_v1::HyprlandGlobalShortcutsManagerV1;

/// App id of every shortcut: binds call `hl.dsp.global("rust-poe-trade:<id>")`.
pub const APP_ID: &str = "rust-poe-trade";

/// The shortcuts of `contracts/hyprland.md`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Shortcut {
    PriceCheck,
    PriceCheckLocked,
    HoldReleased,
}

impl Shortcut {
    pub const ALL: [Self; 3] = [Self::PriceCheck, Self::PriceCheckLocked, Self::HoldReleased];

    #[must_use]
    pub fn id(self) -> &'static str {
        match self {
            Self::PriceCheck => "price-check",
            Self::PriceCheckLocked => "price-check-locked",
            Self::HoldReleased => "hold-released",
        }
    }

    #[must_use]
    pub fn description(self) -> &'static str {
        match self {
            Self::PriceCheck => "Price check the item under the cursor",
            Self::PriceCheckLocked => "Price check the item under the cursor, locked window",
            Self::HoldReleased => "Modifier key released (closes the quick price check)",
        }
    }

    /// `rust-poe-trade:<id>`, the argument of `hl.dsp.global`.
    #[must_use]
    pub fn global_name(self) -> String {
        format!("{APP_ID}:{}", self.id())
    }
}

/// A shortcut press or release, with the compositor's timestamp.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShortcutEvent {
    pub shortcut: Shortcut,
    pub pressed: bool,
    /// `CLOCK_MONOTONIC` time of the event.
    pub time: Duration,
}

struct State<F> {
    on_event: F,
}

impl<F> Dispatch<wl_registry::WlRegistry, GlobalListContents> for State<F> {
    fn event(
        _: &mut Self,
        _: &wl_registry::WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl<F> Dispatch<HyprlandGlobalShortcutsManagerV1, ()> for State<F> {
    fn event(
        _: &mut Self,
        _: &HyprlandGlobalShortcutsManagerV1,
        _: <HyprlandGlobalShortcutsManagerV1 as wayland_client::Proxy>::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

fn time(sec_hi: u32, sec_lo: u32, nsec: u32) -> Duration {
    Duration::new((u64::from(sec_hi) << 32) | u64::from(sec_lo), nsec)
}

impl<F: FnMut(ShortcutEvent)> Dispatch<HyprlandGlobalShortcutV1, Shortcut> for State<F> {
    fn event(
        state: &mut Self,
        _: &HyprlandGlobalShortcutV1,
        event: hyprland_global_shortcut_v1::Event,
        shortcut: &Shortcut,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let (pressed, time) = match event {
            hyprland_global_shortcut_v1::Event::Pressed {
                tv_sec_hi,
                tv_sec_lo,
                tv_nsec,
            } => (true, time(tv_sec_hi, tv_sec_lo, tv_nsec)),
            hyprland_global_shortcut_v1::Event::Released {
                tv_sec_hi,
                tv_sec_lo,
                tv_nsec,
            } => (false, time(tv_sec_hi, tv_sec_lo, tv_nsec)),
        };
        (state.on_event)(ShortcutEvent {
            shortcut: *shortcut,
            pressed,
            time,
        });
    }
}

/// Registers every [`Shortcut`] and calls `on_event` from a dedicated thread for each press and
/// release. Registration is checked before returning; the shortcuts live as long as the process.
///
/// # Errors
///
/// No Wayland connection, or the compositor lacks the protocol.
pub fn register(on_event: impl FnMut(ShortcutEvent) + Send + 'static) -> Result<()> {
    let wayland = |e: &dyn std::fmt::Display| Error::Wayland(e.to_string());
    let conn = Connection::connect_to_env().map_err(|e| wayland(&e))?;
    let (globals, mut queue) = registry_queue_init::<State<_>>(&conn).map_err(|e| wayland(&e))?;
    let qh = queue.handle();
    let manager: HyprlandGlobalShortcutsManagerV1 = globals
        .bind(&qh, 1..=1, ())
        .map_err(|_| Error::Wayland("hyprland_global_shortcuts_manager_v1 is missing".into()))?;
    let shortcuts: Vec<HyprlandGlobalShortcutV1> = Shortcut::ALL
        .iter()
        .map(|s| {
            manager.register_shortcut(
                s.id().to_owned(),
                APP_ID.to_owned(),
                s.description().to_owned(),
                String::new(),
                &qh,
                *s,
            )
        })
        .collect();
    let mut state = State { on_event };
    // a protocol error (an id already registered…) shows up here
    queue.roundtrip(&mut state).map_err(|e| wayland(&e))?;

    std::thread::Builder::new()
        .name("global-shortcuts".into())
        .spawn(move || {
            let _keep = (manager, shortcuts, conn);
            loop {
                if let Err(e) = queue.blocking_dispatch(&mut state) {
                    tracing::error!(error = %e, "global shortcuts connection lost");
                    break;
                }
            }
        })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn global_names() {
        assert_eq!(
            Shortcut::PriceCheck.global_name(),
            "rust-poe-trade:price-check"
        );
        assert_eq!(
            Shortcut::HoldReleased.global_name(),
            "rust-poe-trade:hold-released"
        );
    }

    #[test]
    fn timestamps() {
        assert_eq!(time(1, 2, 3), Duration::new((1 << 32) + 2, 3));
    }
}
