//! Checks the Wayland side against the running Hyprland: registers the global shortcuts,
//! reads the cursor and the clipboard (read only), then exits.

use hypr::clipboard::{Clipboard, WaylandClipboard, is_poe_item};
use hypr::global_shortcuts;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let hypr = hypr::Hyprland::from_env()?;
    global_shortcuts::register(|event| println!("{event:?}"))?;
    println!("shortcuts registered");
    let pos = hypr.cursor_pos()?;
    println!("cursor at {}, {}", pos.x, pos.y);
    let text = WaylandClipboard.read()?;
    println!(
        "clipboard: {} bytes, item: {}",
        text.len(),
        is_poe_item(&text)
    );
    let shortcuts = hypr.request("globalshortcuts")?;
    for line in shortcuts.lines().filter(|l| l.contains("rust-poe-trade")) {
        println!("hyprctl globalshortcuts: {line}");
    }
    Ok(())
}
