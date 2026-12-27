//! Standalone CPU benchmark. Run with cargo bench --bench throughput.
use std::hint::black_box;
use std::time::Instant;
use tfb_ta::*;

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
    let bar = Ohlc {
        open: 102.,
        high: 103.2,
        low: 100.,
        close: 103.,
    };
    let input = SingleCandle {
        current: bar,
        context: Context::from_bars(&[bar; 10], Trend::Downtrend, 0.1).unwrap(),
    };
    measure("doji", 20000, || doji(black_box(&input)).unwrap());
    measure("hammer", 20000, || hammer(black_box(&input)).unwrap());
    let pair = CandlePair {
        first: bar,
        second: bar,
        context: input.context,
        price_tolerance_ticks: 0.,
    };
    measure("bullish", 20000, || {
        bullish_engulfing(black_box(&pair)).unwrap()
    });
    measure("bearish", 20000, || {
        bearish_engulfing(black_box(&pair)).unwrap()
    });
    let bars: Vec<_> = (0..512)
        .map(|i| PivotBar {
            timestamp: format!("{i:04}"),
            prices: bar.into(),
        })
        .collect();
    measure("512 pivot inputs", 1000, || {
        detect_causal_pivots(black_box(&bars), 3, 3, 0.).unwrap()
    });
    let input = LevelInput {
        bars: bars
            .iter()
            .map(|b| LevelBar {
                timestamp: b.timestamp.clone(),
                prices: bar,
                volume: 1.,
                basis: "raw".into(),
                benchmark: None,
            })
            .collect(),
        parameters: Default::default(),
    };
    measure("512 level inputs", 1000, || {
        rolling_support_and_resistance(black_box(&input)).unwrap()
    });
}
