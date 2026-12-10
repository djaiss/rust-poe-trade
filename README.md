# rust-poe-trade

A price checker for Path of Exile on Linux with Hyprland, ported from
[Awakened PoE Trade](https://github.com/SnosMe/awakened-poe-trade) (APT).

Hover an item in the game and press `Ctrl + D`: a window opens next to the cursor with the
item's filters and the listings of the official trade site, like in APT. It is written in Rust
with no web view: it uses about 30 MB of memory and no CPU while waiting.

## Requirements

- Linux with [Hyprland](https://hyprland.org) 0.56 or later (Lua configuration), for example
  [Omarchy](https://omarchy.org). Other compositors and operating systems are not supported.
- Path of Exile 1 (Steam, through Proton).
- Rust 1.93 or later to build it.

## Installation

```sh
git clone https://github.com/djaiss/rust-poe-trade
cd rust-poe-trade
cargo install --locked --path crates/app
```

This installs `rust-poe-trade` in `~/.cargo/bin`.

## Starting it with Hyprland

Add this to your Hyprland configuration so that it starts with your session:

```lua
hl.on("hyprland.start", function()
  hl.exec_cmd("rust-poe-trade")
end)
```

On Omarchy, add `o.launch_on_start("rust-poe-trade")` to `~/.config/hypr/autostart.lua`.

Or start it by hand from a terminal before launching the game. It shows nothing until you use a
shortcut. Logs go to the terminal; use `RUST_LOG=rust_poe_trade=debug` for more detail.

The shortcuts are added to Hyprland while the game has the focus, and removed when it loses it,
so they do not take `Ctrl + D` away from other applications.

## Shortcuts

| Shortcut | Action |
|----------|--------|
| Hold `Ctrl`, press `D` | Price check the item under the cursor. Release `Ctrl` and move the mouse away to close the window. To use it, move the mouse into it while still holding `Ctrl`, or click in it; it then closes when the mouse leaves it. |
| `Ctrl + Alt + D` | Price check in locked mode: the window stays open until you close it. |
| `Escape` or `Ctrl + W` | Close the window. |
| A click in the game | Close the window and give the focus back to the game. |

In the window you can:

- change the stats and item filters, then search again;
- open the search on the trade site (`Trade ↗`);
- see the poe.ninja price and its 7-day trend, and the divine/chaos rate in the title bar;
- click the league name in the title bar to choose another league.

## Configuration

The configuration is in `~/.config/rust-poe-trade/config.json`. On the first run it is imported
from APT's configuration (`~/.config/awakened-poe-trade/apt-data/config.json`) if it exists, so
your shortcuts and league carry over. It uses the same keys as APT, for example `hotkey`,
`hotkeyHold`, `hotkeyLocked` and `leagueId`.

## Differences with APT

- Linux and Hyprland only, and only the price check: no other widgets (map check, stash search,
  item info, and so on), no settings window. Edit `config.json` instead.
- English game client only.
- The league list opens under the window's title bar instead of in the settings.
- The small price trend chart is not drawn: the arrow and the percentage are shown.
- The value of a stack is shown above the listings rather than below.

## Development

```sh
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```

`RPT_DEBUG_ITEM=tests/fixtures/items/doom-song.txt cargo run -p rust-poe-trade` opens the window
with an item text, without the game.

The filters and trade requests are checked against APT itself: `tools/apt-oracle` runs APT's
code on the item texts of `tests/fixtures/items` and records what it produces in
`tests/fixtures/expected`, which the tests compare with.

## License

MIT, like Awakened PoE Trade. See [LICENSE](LICENSE).
