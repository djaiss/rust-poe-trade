//! Parsing time of every fixture (budget: under 1 ms per item).

use criterion::{Criterion, criterion_group, criterion_main};
use std::hint::black_box;
use std::path::Path;

fn items() -> Vec<String> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/items");
    let mut paths: Vec<_> = std::fs::read_dir(dir)
        .expect("fixtures")
        .map(|e| e.expect("entry").path())
        .collect();
    paths.sort();
    paths
        .iter()
        .map(|p| std::fs::read_to_string(p).expect("item text"))
        .collect()
}

fn parse_all(c: &mut Criterion) {
    let items = items();
    // warm the lazily built data (client strings, indexes)
    for text in &items {
        let _ = poe_parser::parse_clipboard(text);
    }
    c.bench_function(&format!("parse {} fixtures", items.len()), |b| {
        b.iter(|| {
            for text in &items {
                let _ = black_box(poe_parser::parse_clipboard(black_box(text)));
            }
        });
    });
}

criterion_group!(benches, parse_all);
criterion_main!(benches);
