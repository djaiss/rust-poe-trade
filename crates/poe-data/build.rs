//! Builds the lookup indexes of the embedded game data, like Awakened PoE Trade's
//! `renderer/src/assets/make-index-files.mjs`, and converts `client_strings.js` to Rust.

use serde_json::Value;
use std::fmt::Write as _;
use std::path::Path;

const DATA: &str = "data/en";

/// 32-bit FNV-1a, as `@sindresorhus/fnv1a` with `{ size: 32 }`.
fn fnv1a(s: &str) -> u32 {
    let mut hash: u32 = 0x811c_9dc5;
    for b in s.as_bytes() {
        hash ^= u32::from(*b);
        hash = hash.wrapping_mul(0x0100_0193);
    }
    hash
}

fn lines(ndjson: &str) -> impl Iterator<Item = (u32, Value)> + '_ {
    let mut start = 0usize;
    ndjson.split_inclusive('\n').filter_map(move |line| {
        let at = start;
        start += line.len();
        let text = line.trim_end();
        (!text.is_empty()).then(|| {
            let value = serde_json::from_str(text).expect("invalid NDJSON line");
            (u32::try_from(at).expect("data too large"), value)
        })
    })
}

fn write_index(out: &mut String, name: &str, mut index: Vec<(u32, u32)>) {
    // JS `Array.prototype.sort` is stable: keep insertion order for equal hashes.
    index.sort_by_key(|(hash, _)| *hash);
    writeln!(
        out,
        "pub(crate) static {name}: [(u32, u32); {}] = [",
        index.len()
    )
    .unwrap();
    for (hash, start) in index {
        writeln!(out, "({hash},{start}),").unwrap();
    }
    out.push_str("];\n");
}

fn build_indexes(out_dir: &Path) {
    let mut out = String::new();

    let stats = std::fs::read_to_string(format!("{DATA}/stats.ndjson")).unwrap();
    let (mut by_ref, mut matchers) = (Vec::new(), Vec::new());
    for (start, value) in lines(&stats) {
        let list = match value.get("stats") {
            Some(Value::Array(stats)) => stats.clone(),
            _ => vec![value],
        };
        for stat in list {
            by_ref.push((fnv1a(stat["ref"].as_str().unwrap()), start));
            for m in stat["matchers"].as_array().unwrap() {
                let key = m
                    .get("advanced")
                    .and_then(Value::as_str)
                    .unwrap_or_else(|| m["string"].as_str().unwrap());
                matchers.push((fnv1a(key), start));
            }
        }
    }
    write_index(&mut out, "STATS_BY_REF", by_ref);
    write_index(&mut out, "STATS_BY_MATCHER", matchers);

    let items = std::fs::read_to_string(format!("{DATA}/items.ndjson")).unwrap();
    let mut seen = std::collections::HashSet::new();
    let (mut by_name, mut by_ref) = (Vec::new(), Vec::new());
    for (start, item) in lines(&items) {
        let ns = item["namespace"].as_str().unwrap();
        let ref_name = item["refName"].as_str().unwrap();
        if seen.insert(format!("{ns}::{ref_name}")) {
            by_name.push((
                fnv1a(&format!("{ns}::{}", item["name"].as_str().unwrap())),
                start,
            ));
            by_ref.push((fnv1a(&format!("{ns}::{ref_name}")), start));
        }
    }
    write_index(&mut out, "ITEMS_BY_NAME", by_name);
    write_index(&mut out, "ITEMS_BY_REF", by_ref);

    std::fs::write(out_dir.join("indexes.rs"), out).unwrap();
}

enum JsValue {
    Str(String),
    Regex(String),
    List(Vec<String>),
}

fn parse_js_string(s: &str) -> (String, &str) {
    let quote = s.chars().next().unwrap();
    let mut out = String::new();
    let mut chars = s[1..].char_indices();
    while let Some((i, c)) = chars.next() {
        match c {
            '\\' => out.push(chars.next().unwrap().1),
            c if c == quote => return (out, &s[i + 2..]),
            c => out.push(c),
        }
    }
    panic!("unterminated string: {s}");
}

fn parse_js_value(v: &str) -> JsValue {
    let v = v.trim().trim_end_matches(',').trim();
    if v.starts_with('/') {
        JsValue::Regex(v[1..v.rfind('/').unwrap()].to_owned())
    } else if let Some(inner) = v.strip_prefix('[') {
        let mut rest = inner.trim_end_matches(']').trim();
        let mut list = Vec::new();
        while !rest.is_empty() {
            let (s, tail) = parse_js_string(rest);
            list.push(s);
            rest = tail.trim_start().trim_start_matches(',').trim_start();
        }
        JsValue::List(list)
    } else {
        JsValue::Str(parse_js_string(v).0)
    }
}

fn build_client_strings(out_dir: &Path) {
    let js = std::fs::read_to_string(format!("{DATA}/client_strings.js")).unwrap();
    let mut fields = Vec::new();
    for line in js.lines() {
        let line = line.trim();
        let Some((key, value)) = line.split_once(": ") else {
            continue;
        };
        if !key
            .chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
        {
            continue;
        }
        fields.push((key.to_ascii_lowercase(), parse_js_value(value)));
    }
    let mut def = String::from(
        "/// Client strings of the English game client (`client_strings.js`).\n#[derive(Debug)]\npub struct ClientStrings {\n",
    );
    let mut init =
        String::from("impl ClientStrings {\n    pub(crate) fn load() -> Self {\n        Self {\n");
    for (name, value) in &fields {
        match value {
            JsValue::Str(s) => {
                writeln!(def, "    pub {name}: &'static str,").unwrap();
                writeln!(init, "            {name}: {s:?},").unwrap();
            }
            JsValue::Regex(r) => {
                writeln!(def, "    pub {name}: regex::Regex,").unwrap();
                writeln!(init, "            {name}: regex::Regex::new({r:?}).expect(\"invalid client string regex\"),").unwrap();
            }
            JsValue::List(l) => {
                writeln!(def, "    pub {name}: &'static [&'static str],").unwrap();
                writeln!(init, "            {name}: &{l:?},").unwrap();
            }
        }
    }
    def.push_str("}\n");
    init.push_str("        }\n    }\n}\n");
    std::fs::write(out_dir.join("client_strings.rs"), def + &init).unwrap();
}

fn main() {
    for f in ["stats.ndjson", "items.ndjson", "client_strings.js"] {
        println!("cargo::rerun-if-changed={DATA}/{f}");
    }
    let out_dir = std::env::var("OUT_DIR").unwrap();
    let out_dir = Path::new(&out_dir);
    build_indexes(out_dir);
    build_client_strings(out_dir);
}
