# tfb-ta

Four candlestick patterns, causal swing points and rolling price levels for The Fintech Builder.

[crates.io](https://crates.io/crates/tfb-ta) · [API reference](https://docs.rs/tfb-ta/latest/tfb_ta/) · [Source](https://github.com/IslamBaraka90/fintech-algorithms-rs/tree/main/crates/tfb-ta)

```sh
cargo add tfb-ta
```

Rust 1.85 or later. The algorithms use safe Rust and run locally.

## Check a candle

```rust
use tfb_ta::{Context, Ohlc, SingleCandle, Trend, doji, hammer};

let history = [Ohlc { open: 100., high: 103., low: 98., close: 102. }; 5];
let input = SingleCandle {
    current: Ohlc { open: 102., high: 103.2, low: 100., close: 103. },
    context: Context::from_bars(&history, Trend::Downtrend, 0.1)?,
};
assert!(hammer(&input)?.matched);
assert!(!doji(&input)?.matched);
# Ok::<(), tfb_ta::Error>(())
```

Supply history **strictly before** the candidate candle or pair. Five prior bars are required. Scales are medians over the last ten available bars. Trend is an input. `Pattern` distinguishes warm-up, failed geometry, wrong context and matches. Read `failed_checks` in evaluation order.

| Detector | Rule |
|---|---|
| `doji` | Body at most 10% of median prior range. The tick guards the score denominator. |
| `hammer` | Downtrend, body at most 75% of median prior body. The lower shadow must reach twice the larger of body and tick. Upper shadow is capped at one quarter of both effective body and tick-floored range. |
| `bullish_engulfing` | In a downtrend the second bullish body contains the prior bearish body. |
| `bearish_engulfing` | In an uptrend the second bearish body contains the prior bullish body. |

For engulfing, equal endpoints are allowed and body width must strictly increase. The reported price tolerance does not relax these inequalities. With `CandleScanner::update` supply the trend immediately before each bar. Pair checks use the prior bar's trend and report zero tolerance. `scan_candles` returns one result per input.

## Confirm a pivot

```rust
use tfb_ta::{Hlc, PivotBar, detect_causal_pivots};

let bars: Vec<_> = [10., 12., 15., 13., 11.].into_iter().enumerate()
    .map(|(i, high)| PivotBar {
        timestamp: format!("2026-01-01T{i:02}:00:00Z"),
        prices: Hlc { high, low: high - 2., close: high - 1. }
    }).collect();
assert!(detect_causal_pivots(&bars[..4], 2, 2, 0.)?.is_empty());
let pivots = detect_causal_pivots(&bars, 2, 2, 0.)?;
assert_eq!((pivots[0].event_index, pivots[0].confirmation_index), (2, 4));
assert_eq!(pivots[0].times(&bars).unwrap().1, "2026-01-01T04:00:00Z");
# Ok::<(), tfb_ta::Error>(())
```

Use `confirmation_index` to time a decision. `PivotDetector` holds only the required window. Ties favor the earlier bar. A separation margin within 1e-12 of the configured threshold passes. One bar can confirm both a high and a low. Batch and stream preserve confirmation order.

## Use previous levels

```rust
use tfb_ta::{LevelBar, Ohlc, RollingLevels};
let mut state = RollingLevels::new(2)?;
for (day, price) in [10., 12., 300.].into_iter().enumerate() {
    let levels = state.update(&LevelBar {
        timestamp: format!("day-{day}"),
        prices: Ohlc { open: price, high: price+1., low: price-1., close: price },
        basis: "raw".into(), volume: 100., benchmark: None,
    })?;
    if day == 2 { assert_eq!(levels.resistance, Some(13.0)); }
}
# Ok::<(), tfb_ta::Error>(())
```

`rolling_support_and_resistance` reports aligned columns, latest values, first ready index and parameters. The default period is 20. On row i use rows [i − period, i) only. Use strictly increasing, consistently formatted timestamps on a common price basis. Invalid updates preserve stream state. Reset state when changing instruments.

These are historical classifications. [Examples, reference methodology and source](https://github.com/IslamBaraka90/fintech-algorithms-rs).
