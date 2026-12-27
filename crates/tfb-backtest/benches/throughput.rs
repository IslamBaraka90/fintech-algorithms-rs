//! Standalone CPU benchmark. Run with cargo bench --bench throughput.
use std::hint::black_box;
use std::time::Instant;
use tfb_backtest::*;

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
    let bars: Vec<_> = (0..1024)
        .map(|i| Bar {
            open_at: i * 2,
            close_at: i * 2 + 1,
            open_cents: 1000 + i % 13,
            close_cents: 1000 + i % 15,
        })
        .collect();
    let c = Config {
        initial_cash_cents: 1_000_000,
        fee_bps: 2,
        slippage_bps: 1,
    };
    let strategy = |v: &View<'_>| Decision::Target((v.history.len() % 13) as u64);
    let r = replay(c, &bars, &[], strategy).unwrap();
    measure("1024 decisions", 750, || {
        replay(c, black_box(&bars), &[], strategy).unwrap()
    });
    measure("audit 1024 rows", 750, || black_box(&r).audit());
}
