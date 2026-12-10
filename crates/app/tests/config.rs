//! `contracts/config.md`: reading, import from APT, defaults, unknown fields kept.

use rust_poe_trade::config::{CollapseListings, Config};
use serde_json::{Value, json};
use std::fs;
use std::path::Path;

fn write(path: &Path, value: &Value) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, serde_json::to_string_pretty(value).unwrap()).unwrap();
}

fn read(path: &Path) -> Value {
    serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap()
}

fn apt_config() -> Value {
    json!({
        "leagueId": "Covens",
        "realm": "pc-ggg",
        "language": "en",
        "fontSize": 18,
        "overlayKey": "Shift + Space",
        "restoreClipboard": false,
        "someAptOnlySetting": { "nested": [1, 2, 3] },
        "widgets": [
            { "wmId": 1, "wmType": "price-check", "hotkey": "D", "hotkeyHold": "Ctrl",
              "hotkeyLocked": "Ctrl + Alt + D", "searchStatRange": 15, "smartInitialSearch": false },
            { "wmId": 2, "wmType": "stash-search", "anchor": { "pos": "tl" } }
        ]
    })
}

#[test]
fn imports_apt_config_on_first_run() {
    let dir = tempfile::tempdir().unwrap();
    let ours = dir.path().join("rust-poe-trade/config.json");
    let apt = dir.path().join("awakened-poe-trade/apt-data/config.json");
    write(&apt, &apt_config());

    let config = Config::load_or_import(&ours, Some(&apt)).unwrap();

    assert_eq!(config.league_id(), Some("Covens"));
    assert!((config.font_size() - 18.0).abs() < f64::EPSILON);
    let pc = config.price_check();
    assert_eq!(pc.hotkey.as_deref(), Some("D"));
    assert_eq!(pc.hotkey_hold, "Ctrl");
    assert_eq!(pc.hotkey_locked.as_deref(), Some("Ctrl + Alt + D"));
    assert!((pc.search_stat_range - 15.0).abs() < f64::EPSILON);
    assert!(!pc.smart_initial_search);
    // missing fields take APT's defaults
    assert!(pc.locked_initial_search);
    assert_eq!(pc.collapse_listings, CollapseListings::Api);
    assert!((pc.api_latency_seconds - 2.0).abs() < f64::EPSILON);
    // the file is written on import
    assert!(ours.exists());
}

#[test]
fn keeps_unknown_fields_when_saving() {
    let dir = tempfile::tempdir().unwrap();
    let ours = dir.path().join("config.json");
    let apt = dir.path().join("apt.json");
    write(&apt, &apt_config());

    let mut config = Config::load_or_import(&ours, Some(&apt)).unwrap();
    config.set_league_id(Some("Standard"));
    config.save().unwrap();

    let saved = read(&ours);
    assert_eq!(saved["leagueId"], "Standard");
    assert_eq!(saved["someAptOnlySetting"], json!({ "nested": [1, 2, 3] }));
    assert_eq!(saved["widgets"][1]["wmType"], "stash-search");
    assert_eq!(saved["widgets"][1]["anchor"], json!({ "pos": "tl" }));
    assert_eq!(saved["widgets"][0]["searchStatRange"], 15);
}

#[test]
fn does_not_import_again_once_created() {
    let dir = tempfile::tempdir().unwrap();
    let ours = dir.path().join("config.json");
    let apt = dir.path().join("apt.json");
    write(&apt, &apt_config());
    let mut config = Config::load_or_import(&ours, Some(&apt)).unwrap();
    config.set_league_id(Some("Standard"));
    config.save().unwrap();

    let config = Config::load_or_import(&ours, Some(&apt)).unwrap();
    assert_eq!(config.league_id(), Some("Standard"));
}

#[test]
fn defaults_without_any_file() {
    let dir = tempfile::tempdir().unwrap();
    let ours = dir.path().join("config.json");
    let config = Config::load_or_import(&ours, Some(&dir.path().join("missing.json"))).unwrap();

    assert_eq!(config.league_id(), None);
    assert!((config.font_size() - 16.0).abs() < f64::EPSILON);
    assert_eq!(config.game_window_class(), "steam_app_238960");
    let pc = config.price_check();
    assert_eq!(pc.hotkey.as_deref(), Some("D"));
    assert_eq!(pc.hotkey_hold, "Ctrl");
    assert_eq!(pc.hotkey_locked.as_deref(), Some("Ctrl + Alt + D"));
    assert!(pc.smart_initial_search && pc.locked_initial_search);
    assert!((pc.search_stat_range - 10.0).abs() < f64::EPSILON);
    assert!(!pc.activate_stock_filter);
    assert!(pc.show_cursor);
    assert_eq!(pc.default_currency, None);
    assert_eq!(config.realm(), "pc-ggg");
    assert_eq!(config.language(), "en");
}

#[test]
fn rejects_invalid_json() {
    let dir = tempfile::tempdir().unwrap();
    let ours = dir.path().join("config.json");
    fs::write(&ours, "{ not json").unwrap();
    assert!(Config::load_or_import(&ours, None).is_err());
}

#[test]
#[ignore = "reads the APT configuration of this machine"]
fn imports_this_machines_apt_config() {
    let apt = Config::apt_path();
    assert!(apt.exists(), "no APT config at {}", apt.display());
    let dir = tempfile::tempdir().unwrap();
    let config = Config::load_or_import(&dir.path().join("config.json"), Some(&apt)).unwrap();
    let pc = config.price_check();
    println!(
        "league={:?} font={} quick={}+{:?} locked={:?}",
        config.league_id(),
        config.font_size(),
        pc.hotkey_hold,
        pc.hotkey,
        pc.hotkey_locked
    );
}
