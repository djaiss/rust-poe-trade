//! Integration with the Hyprland compositor (`contracts/hyprland.md`).
//!
//! Talks to Hyprland's Unix sockets directly, without spawning `hyprctl`.

pub mod binds;
pub mod clipboard;
pub mod events;
pub mod game;
pub mod global_shortcuts;
pub mod input;
pub mod ipc;
pub mod shortcut_format;
pub mod tracker;

pub use events::Event;
pub use game::GameWindow;
pub use ipc::Hyprland;

/// Errors of the Hyprland integration.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(
        "HYPRLAND_INSTANCE_SIGNATURE is not set: rust-poe-trade must run inside a Hyprland session"
    )]
    NotHyprland,
    #[error("XDG_RUNTIME_DIR is not set")]
    NoRuntimeDir,
    #[error("Hyprland socket error: {0}")]
    Io(#[from] std::io::Error),
    #[error("unexpected Hyprland reply to `{command}`: {reply}")]
    Reply { command: String, reply: String },
    #[error("invalid JSON from Hyprland for `{command}`: {source}")]
    Json {
        command: String,
        source: serde_json::Error,
    },
    #[error("Reading clipboard timed out")]
    ClipboardTimeout,
    #[error("Wayland: {0}")]
    Wayland(String),
    #[error("unsupported shortcut `{0}`")]
    Shortcut(String),
}

pub type Result<T, E = Error> = std::result::Result<T, E>;
