# rust-poe-trade

**Check the price of a Path of Exile item in one keystroke, on Linux.**

Put your mouse over an item in the game, press `Ctrl + D`, and a window shows you what the item
sells for on the official trade site.

It works like [Awakened PoE Trade](https://github.com/SnosMe/awakened-poe-trade), but it is made
for Linux with Hyprland and stays light: about 30 MB of memory, nothing running while you play.

## What you need

- Linux with **Hyprland** (for example **Omarchy**)
- **Path of Exile 1**, in English, on Steam
- **Rust**, to install it ([rustup.rs](https://rustup.rs))

## Install

Open a terminal and run:

```sh
git clone https://github.com/djaiss/rust-poe-trade
cd rust-poe-trade
cargo install --locked --path crates/app
```

## Start it

Run this in a terminal, then launch the game:

```sh
rust-poe-trade
```

Nothing appears: it waits in the background until you press the shortcut in the game.

**To start it automatically** when you log in:

- On **Omarchy**, add this line to `~/.config/hypr/autostart.lua`:

  ```lua
  o.launch_on_start("rust-poe-trade")
  ```

- On **Hyprland**, add this to your configuration:

  ```lua
  hl.on("hyprland.start", function()
    hl.exec_cmd("rust-poe-trade")
  end)
  ```

## Use it

| Press | What happens |
|-------|--------------|
| `Ctrl + D` | Shows the price of the item under your mouse. Let go of `Ctrl` and move the mouse away: the window closes. |
| `Ctrl + Alt + D` | Same, but the window stays open until you close it. |
| `Escape` | Closes the window. |

To use the window opened with `Ctrl + D`, keep `Ctrl` held and move your mouse into it.

In the window you can:

- turn the item's stats on or off and search again;
- see the poe.ninja price and whether it went up or down this week;
- open the same search on the trade website with **Trade ↗**;
- change the league by clicking its name at the top.

The shortcuts only work while the game is in front, so `Ctrl + D` still works normally in your
other apps.

## Settings

If you used Awakened PoE Trade before, your shortcuts and league are imported automatically the
first time.

Settings are saved in `~/.config/rust-poe-trade/config.json`.

## Not supported

- Other systems than Linux with Hyprland
- Path of Exile 2, or the game in another language than English
- The other tools of Awakened PoE Trade (map check, stash search…): only the price check is here

## License

MIT. See [LICENSE](LICENSE).
