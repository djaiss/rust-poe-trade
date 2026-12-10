//! Configuration, compatible with Awakened PoE Trade's `config.json` (`contracts/config.md`).
//!
//! The file is kept as a JSON object so that fields this application does not know (APT's
//! other settings and widgets) are read, kept and written back unchanged. Defaults come from
//! APT's `renderer/src/web/Config.ts` and `price-check/PriceCheckWindow.vue`.

use serde_json::{Map, Value, json};
use std::fs;
use std::path::{Path, PathBuf};

/// Default window class of Path of Exile under Steam/Proton.
pub const DEFAULT_GAME_CLASS: &str = "steam_app_238960";

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("cannot read or write {path}: {source}")]
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("{path} is not valid JSON: {source}")]
    Json {
        path: PathBuf,
        source: serde_json::Error,
    },
    #[error("{0} must contain a JSON object")]
    NotAnObject(PathBuf),
}

/// `collapseListings` of the price check widget.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CollapseListings {
    App,
    Api,
}

/// Settings of the price check widget (`PriceCheckWidget` in APT).
#[derive(Debug, Clone, PartialEq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "mirrors APT's settings, one field per option"
)]
pub struct PriceCheckSettings {
    pub hotkey: Option<String>,
    pub hotkey_hold: String,
    pub hotkey_locked: Option<String>,
    pub smart_initial_search: bool,
    pub locked_initial_search: bool,
    pub search_stat_range: f64,
    pub collapse_listings: CollapseListings,
    pub activate_stock_filter: bool,
    pub api_latency_seconds: f64,
    pub show_cursor: bool,
    pub default_currency: Option<String>,
}

/// Default price check widget, as `initInstance` in APT's `PriceCheckWindow.vue`.
fn default_price_check() -> Map<String, Value> {
    let Value::Object(map) = json!({
        "wmId": 0,
        "wmType": "price-check",
        "wmTitle": "",
        "wmWants": "hide",
        "wmZorder": "exclusive",
        "wmFlags": ["hide-on-blur", "menu::skip"],
        "showRateLimitState": false,
        "apiLatencySeconds": 2,
        "collapseListings": "api",
        "smartInitialSearch": true,
        "lockedInitialSearch": true,
        "activateStockFilter": false,
        "builtinBrowser": false,
        "hotkey": "D",
        "hotkeyHold": "Ctrl",
        "hotkeyLocked": "Ctrl + Alt + D",
        "showSeller": false,
        "searchStatRange": 10,
        "showCursor": true,
        "requestPricePrediction": false,
        "merchantOnly": true,
        "defaultCurrency": null
    }) else {
        unreachable!()
    };
    map
}

/// Top-level defaults used by this application (`defaultConfig()` in APT's `Config.ts`).
fn default_top_level() -> Map<String, Value> {
    let Value::Object(map) = json!({
        "leagueId": null,
        "realm": "pc-ggg",
        "language": "en",
        "fontSize": 16,
        "overlayKey": "Shift + Space",
        "restoreClipboard": false,
        "widgets": [],
        "rustPoeTrade": { "gameWindowClass": DEFAULT_GAME_CLASS }
    }) else {
        unreachable!()
    };
    map
}

/// Adds the keys of `defaults` missing from `target`, recursively for objects.
fn fill_defaults(target: &mut Map<String, Value>, defaults: Map<String, Value>) {
    for (key, default) in defaults {
        match (target.get_mut(&key), default) {
            (None, default) => {
                target.insert(key, default);
            }
            (Some(Value::Object(existing)), Value::Object(default)) => {
                fill_defaults(existing, default);
            }
            _ => {}
        }
    }
}

/// The application configuration.
#[derive(Debug, Clone)]
pub struct Config {
    path: PathBuf,
    raw: Map<String, Value>,
}

impl Config {
    /// `$XDG_CONFIG_HOME/rust-poe-trade/config.json`.
    #[must_use]
    pub fn default_path() -> PathBuf {
        config_home().join("rust-poe-trade").join("config.json")
    }

    /// APT's configuration file, `$XDG_CONFIG_HOME/awakened-poe-trade/apt-data/config.json`.
    #[must_use]
    pub fn apt_path() -> PathBuf {
        config_home()
            .join("awakened-poe-trade")
            .join("apt-data")
            .join("config.json")
    }

    /// Loads `path`. If it does not exist, imports `apt_path` when it exists (first run), or
    /// starts from the defaults, and writes the result to `path`.
    pub fn load_or_import(path: &Path, apt_path: Option<&Path>) -> Result<Self, Error> {
        let (raw, created) = match read_object(path)? {
            Some(raw) => (raw, false),
            None => match apt_path.map(read_object).transpose()?.flatten() {
                Some(apt) => {
                    tracing::info!("importing Awakened PoE Trade configuration");
                    (apt, true)
                }
                None => (Map::new(), true),
            },
        };
        let mut config = Self {
            path: path.to_owned(),
            raw,
        };
        config.apply_defaults();
        if created {
            config.save()?;
        }
        Ok(config)
    }

    fn apply_defaults(&mut self) {
        fill_defaults(&mut self.raw, default_top_level());
        let widgets = self
            .raw
            .get_mut("widgets")
            .and_then(Value::as_array_mut)
            .expect("widgets default is an array");
        match widgets
            .iter_mut()
            .find(|w| w.get("wmType").and_then(Value::as_str) == Some("price-check"))
            .and_then(Value::as_object_mut)
        {
            Some(widget) => fill_defaults(widget, default_price_check()),
            None => widgets.push(Value::Object(default_price_check())),
        }
    }

    /// Writes the configuration to its file.
    pub fn save(&self) -> Result<(), Error> {
        let io = |source| Error::Io {
            path: self.path.clone(),
            source,
        };
        if let Some(dir) = self.path.parent() {
            fs::create_dir_all(dir).map_err(io)?;
        }
        let text = serde_json::to_string_pretty(&self.raw).expect("JSON values serialize");
        // write then rename, so a crash never leaves a truncated file
        let tmp = self.path.with_extension("json.tmp");
        fs::write(&tmp, text).map_err(io)?;
        fs::rename(&tmp, &self.path).map_err(io)
    }

    fn str_at(&self, key: &str) -> Option<&str> {
        self.raw.get(key).and_then(Value::as_str)
    }

    #[must_use]
    pub fn league_id(&self) -> Option<&str> {
        self.str_at("leagueId")
    }

    pub fn set_league_id(&mut self, league: Option<&str>) {
        self.raw
            .insert("leagueId".into(), league.map_or(Value::Null, Value::from));
    }

    /// `accountName`: marks the user's own listings.
    #[must_use]
    pub fn account_name(&self) -> &str {
        self.str_at("accountName").unwrap_or("")
    }

    #[must_use]
    pub fn realm(&self) -> &str {
        self.str_at("realm").unwrap_or("pc-ggg")
    }

    #[must_use]
    pub fn language(&self) -> &str {
        self.str_at("language").unwrap_or("en")
    }

    #[must_use]
    pub fn font_size(&self) -> f64 {
        self.raw
            .get("fontSize")
            .and_then(Value::as_f64)
            .unwrap_or(16.0)
    }

    #[must_use]
    pub fn game_window_class(&self) -> &str {
        self.raw
            .get("rustPoeTrade")
            .and_then(|v| v.get("gameWindowClass"))
            .and_then(Value::as_str)
            .unwrap_or(DEFAULT_GAME_CLASS)
    }

    /// Settings of the price check widget, with APT's defaults for missing fields.
    #[must_use]
    pub fn price_check(&self) -> PriceCheckSettings {
        let empty = Map::new();
        let widget = self
            .raw
            .get("widgets")
            .and_then(Value::as_array)
            .and_then(|ws| {
                ws.iter()
                    .find(|w| w.get("wmType").and_then(Value::as_str) == Some("price-check"))
            })
            .and_then(Value::as_object)
            .unwrap_or(&empty);
        let defaults = default_price_check();
        let get = |key: &str| widget.get(key).or_else(|| defaults.get(key));
        let string = |key: &str| get(key).and_then(Value::as_str).map(str::to_owned);
        let boolean = |key: &str| get(key).and_then(Value::as_bool).unwrap_or(false);
        let number = |key: &str| get(key).and_then(Value::as_f64).unwrap_or(0.0);
        PriceCheckSettings {
            hotkey: string("hotkey"),
            hotkey_hold: string("hotkeyHold").unwrap_or_else(|| "Ctrl".into()),
            hotkey_locked: string("hotkeyLocked"),
            smart_initial_search: boolean("smartInitialSearch"),
            locked_initial_search: boolean("lockedInitialSearch"),
            search_stat_range: number("searchStatRange"),
            collapse_listings: if string("collapseListings").as_deref() == Some("app") {
                CollapseListings::App
            } else {
                CollapseListings::Api
            },
            activate_stock_filter: boolean("activateStockFilter"),
            api_latency_seconds: number("apiLatencySeconds"),
            show_cursor: boolean("showCursor"),
            default_currency: string("defaultCurrency"),
        }
    }
}

fn config_home() -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME")
        .filter(|p| !p.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .unwrap_or_else(|| PathBuf::from(".config"))
}

/// Reads a JSON object from `path`, or `None` if the file does not exist.
fn read_object(path: &Path) -> Result<Option<Map<String, Value>>, Error> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(source) => {
            return Err(Error::Io {
                path: path.to_owned(),
                source,
            });
        }
    };
    match serde_json::from_str(&text) {
        Ok(Value::Object(map)) => Ok(Some(map)),
        Ok(_) => Err(Error::NotAnObject(path.to_owned())),
        Err(source) => Err(Error::Json {
            path: path.to_owned(),
            source,
        }),
    }
}
