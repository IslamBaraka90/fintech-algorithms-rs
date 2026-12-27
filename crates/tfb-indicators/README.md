# tfb-indicators

Streaming and batch SMA, EMA, Wilder RMA, MACD, RSI, true range, ATR and Bollinger Bands.

[crates.io](https://crates.io/crates/tfb-indicators) · [API reference](https://docs.rs/tfb-indicators/latest/tfb_indicators/) · [Source](https://github.com/IslamBaraka90/fintech-algorithms-rs/tree/main/crates/tfb-indicators)

## Install

```sh
cargo add tfb-indicators
```

Rust 1.85 or later. Cargo uses `tfb_indicators` as the Rust import name. The library is written in safe Rust.

## Batch and streaming calculations

```rust
use tfb_indicators::{Sma, sma};

let prices = [100.0, 105.0, 101.0, 102.0];
let batch = sma(&prices, 3)?;
assert_eq!(batch, [None, None, Some(102.0), Some(308.0 / 3.0)]);

let mut live = Sma::new(3)?;
for (&price, expected) in prices.iter().zip(batch) {
    assert_eq!(live.update(price)?, expected);
}
live.reset();
assert_eq!(live.update(101.0)?, None);
# Ok::<(), tfb_indicators::Error>(())
```

```rust
use tfb_indicators::{atr, bollinger_bands, macd, rsi};

let close = [10.0, 11.0, 12.0, 13.0];
let points = macd(&close, 2, 3, 2)?;
assert_eq!(points[3].histogram, Some(0.0));
assert_eq!(rsi(&close, 3)?[3], Some(100.0));
let bands = bollinger_bands(&close, 2, 2.0)?;
assert_eq!(bands[3].stddev, Some(0.5));
let range = atr(&[11.0, 12.0], &[9.0, 10.0], &close[..2], 2)?;
assert_eq!(range[1].atr, Some(2.0));
# Ok::<(), tfb_indicators::Error>(())
```

## Conventions

One output per observation. `None` preserves a warm-up slot or undefined result. First indices below are zero based.

| Batch | Stream | First value and convention |
|---|---|---|
| `sma` | `Sma` | n − 1, trailing arithmetic mean |
| `ema` | `Ema` | n − 1, SMA seed, weight 2 / (n + 1) |
| `rma` | `Rma` | n − 1, SMA seed, weight 1 / n |
| `macd` | `Macd` | Spread at slow − 1. Signal and histogram at slow + signal − 2. Default stream spans 12, 26, 9. |
| `rsi` | `Rsi` | n, after n changes. A flat series yields 50. One-sided gains or losses yield 100 or 0. |
| `true_range` | `TrueRange` | 0, high minus low. Ties prefer intrabar range, then high gap, then low gap. |
| `atr` | `Atr` | n − 1, SMA seed over true ranges, then Wilder smoothing |
| `bollinger_bands` | `BollingerBands` | n − 1, population variance. %B is fractional and unclipped. Zero width gives `None`. |

A positive integer period counts observations. SMA, EMA, RMA and MACD accept an empty slice. The remaining batch routines require at least one row. Reject missing or non-finite inputs before computing a signal. An invalid streaming update preserves the last good state.

True range and ATR use aligned high, low and close columns in batch, and `Hlc` in streams. Use `TrueRange::default()` and `new` on the other states. Use `reset` before changing instruments. SMA stores one window. Bands use two passes per window to reproduce summation order. Other states store constant history.

`adjusted_ema` and `time_aware_ema` cover alternate EMA conventions. [Algorithm guide](https://github.com/IslamBaraka90/fintech-algorithms-rs/blob/main/docs/ALGORITHMS.md).
