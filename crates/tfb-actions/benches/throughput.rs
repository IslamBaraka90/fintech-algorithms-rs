//! Standalone CPU benchmark. Run with cargo bench --bench throughput.
use std::hint::black_box;
use std::time::Instant;
use tfb_actions::*;

fn measure<T>(name: &str, iterations: u32, mut run: impl FnMut() -> T) {
    for _ in 0..100 {
        black_box(run());
    }
    let start = Instant::now();
    for _ in 0..iterations {
        black_box(run());
    }
    println!(
        "{name} ({iterations} calls): {:?} per call",
        start.elapsed() / iterations
    );
}
fn main() {
    let x = SplitInput {
        prices: vec![10.; 512],
        volumes: vec![100.; 512],
        event_index: 256,
        post_split_shares_per_pre_split_share: 2.,
    };
    measure("512 split rows", 5000, || {
        backward_split_adjustment(black_box(&x)).unwrap()
    });
    let data = include_str!("../tests/sample.json");
    let examples: serde_json::Value = serde_json::from_str(data).unwrap();
    let d = serde_json::from_value(examples["dividend"].clone()).unwrap();
    let m = serde_json::from_value(examples["membership"].clone()).unwrap();
    let a = serde_json::from_value(examples["notices"].clone()).unwrap();
    measure("dividend", 10000, || {
        cash_dividend_adjustment(black_box(&d)).unwrap()
    });
    measure("membership", 5000, || {
        historical_constituents(black_box(&m)).unwrap()
    });
    measure("reconciliation", 5000, || {
        reconcile_corporate_action(black_box(&a)).unwrap()
    });
}
