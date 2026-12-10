//! Golden test: filters and presets must match APT's `createPresets`
//! (`tests/fixtures/expected/*.json`, field `presets`) for every fixture.

use poe_trade::filters::{CollapseListings, PresetOptions, create_presets};
use poe_trade::query::bulk::{create_bulk_request, have_for};
use poe_trade::query::trade::create_trade_request;
use poe_trade::query::{TradeMode, api_to_satisfy_search};
use serde_json::{Map, Value};
use std::path::{Path, PathBuf};

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures")
}

/// `PRESET_OPTIONS` of `tools/apt-oracle/generate.mjs`.
fn options() -> PresetOptions {
    PresetOptions {
        league: "Standard".to_owned(),
        merchant_only: true,
        currency: None,
        collapse_listings: CollapseListings::Api,
        activate_stock_filter: false,
        use_en: false,
        search_stat_range: 10.0,
    }
}

/// Database records by reference (as the parser serialises them) and numbers as `f64`.
fn normalize(value: Value) -> Value {
    match value {
        Value::Object(map) => {
            if let (Some(Value::String(ns)), Some(Value::String(r))) =
                (map.get("namespace"), map.get("refName"))
            {
                return Value::String(format!("{ns}::{r}"));
            }
            if let (Some(Value::String(r)), Some(_)) = (map.get("ref"), map.get("matchers")) {
                return Value::String(r.clone());
            }
            Value::Object(
                map.into_iter()
                    .map(|(k, v)| {
                        let v = match (k.as_str(), v) {
                            ("translation", Value::Object(t)) => {
                                t.get("string").cloned().unwrap_or(Value::Null)
                            }
                            (_, v) => normalize(v),
                        };
                        (k, v)
                    })
                    .collect::<Map<_, _>>(),
            )
        }
        Value::Array(a) => Value::Array(a.into_iter().map(normalize).collect()),
        Value::Number(n) => n
            .as_f64()
            .and_then(serde_json::Number::from_f64)
            .map_or(Value::Null, Value::Number),
        v => v,
    }
}

/// Path and values of the first difference.
fn first_diff(path: &str, a: &Value, b: &Value) -> Option<String> {
    match (a, b) {
        (Value::Object(x), Value::Object(y)) => {
            let mut keys: Vec<&String> = x.keys().chain(y.keys()).collect();
            keys.sort();
            keys.dedup();
            keys.into_iter().find_map(|k| {
                let (va, vb) = (
                    x.get(k).unwrap_or(&Value::Null),
                    y.get(k).unwrap_or(&Value::Null),
                );
                if x.contains_key(k) != y.contains_key(k) {
                    return Some(format!("{path}.{k}: rust={va} apt={vb}"));
                }
                first_diff(&format!("{path}.{k}"), va, vb)
            })
        }
        (Value::Array(x), Value::Array(y)) if x.len() == y.len() => x
            .iter()
            .zip(y)
            .enumerate()
            .find_map(|(i, (va, vb))| first_diff(&format!("{path}[{i}]"), va, vb)),
        _ if a == b => None,
        _ => {
            let short = |v: &Value| {
                let s = v.to_string();
                if s.len() > 300 {
                    format!("{}…", &s[..300])
                } else {
                    s
                }
            };
            Some(format!("{path}: rust={} apt={}", short(a), short(b)))
        }
    }
}

#[test]
fn presets_and_query_match_apt() {
    let dir = fixtures();
    let mut names: Vec<PathBuf> = std::fs::read_dir(dir.join("items"))
        .expect("fixtures")
        .map(|e| e.expect("entry").path())
        .filter(|p| p.extension().is_some_and(|e| e == "txt"))
        .collect();
    names.sort();
    assert_ne!(names.len(), 0, "no fixtures");

    let opts = options();
    let mut failures = Vec::new();
    for path in &names {
        let name = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or_default();
        let text = std::fs::read_to_string(path).expect("item text");
        let expected: Value = serde_json::from_str(
            &std::fs::read_to_string(dir.join("expected").join(format!("{name}.json")))
                .expect("expected json, run tools/apt-oracle"),
        )
        .expect("valid json");
        let Ok(item) = poe_parser::parse_clipboard(&text) else {
            continue;
        };
        let details = serde_json::to_value(poe_trade::prices::details_id(&item)).expect("json");
        if let Some(diff) = first_diff(".detailsId", &details, &expected["detailsId"]) {
            failures.push(format!("{name}: {diff}"));
        }
        let presets = create_presets(&item, &opts);
        let actual = normalize(match &presets {
            Ok(p) => serde_json::to_value(p).expect("serializable"),
            Err(e) => serde_json::json!({ "thrown": e.0 }),
        });
        if let Some(diff) = first_diff(".presets", &actual, &normalize(expected["presets"].clone()))
        {
            failures.push(format!("{name}: {diff}"));
            continue;
        }
        let Ok(presets) = presets else { continue };
        let active = presets.active().expect("active preset");

        let mode = api_to_satisfy_search(&item, &active.stats, &active.filters);
        if expected["tradeMode"] != mode.as_str() {
            failures.push(format!(
                "{name}: .tradeMode: rust={} apt={}",
                mode.as_str(),
                expected["tradeMode"]
            ));
            continue;
        }
        let actual = normalize(if mode == TradeMode::Trade {
            match create_trade_request(&active.filters, &active.stats) {
                Ok(q) => q,
                Err(e) => serde_json::json!({ "thrown": e.0 }),
            }
        } else {
            create_bulk_request(&active.filters, &item, &have_for(&item))
        });
        if let Some(diff) = first_diff(
            ".tradeQuery",
            &actual,
            &normalize(expected["tradeQuery"].clone()),
        ) {
            failures.push(format!("{name}: {diff}"));
        }
    }
    assert!(
        failures.is_empty(),
        "{}/{} fixtures differ from APT:\n{}",
        failures.len(),
        names.len(),
        failures.join("\n")
    );
}
