# tfb-market-data

Session-aware bars, quote quality, trade reconciliation and point-in-time market data.

[crates.io](https://crates.io/crates/tfb-market-data) · [API reference](https://docs.rs/tfb-market-data/latest/tfb_market_data/) · [Source](https://github.com/IslamBaraka90/fintech-algorithms-rs/tree/main/crates/tfb-market-data)

## Install

```sh
cargo add tfb-market-data
```

Rust 1.85 or later. Cargo uses `tfb_market_data` as the Rust import name. The library is written in safe Rust.

## Aggregate complete trades

```rust
use tfb_market_data::{Trade, VolumeBarConfig, volume_bars};

let trade = |id: &str, volume| Trade {
    trade_id: id.into(), session: "morning".into(), symbol: "DEMO".into(),
    timestamp: "2026-01-05T14:30:00.000Z".into(), sequence: None,
    price: 10.0, volume, currency: "USD".into(),
};
let tape = [trade("one", 75.0), trade("two", 35.0)];
let bars = volume_bars(&tape, &VolumeBarConfig::new(100.0))?;
assert_eq!(bars[0].volume, 110.0);
assert_eq!(bars[0].prices.close, 10.0);
# Ok::<(), tfb_market_data::Error>(())
```

## Exclude a future revision

```rust
use tfb_market_data::{BitemporalRecord, as_of_snapshot, leakage_audit};

let row = BitemporalRecord {
    entity: "DEMO".into(), feature: "close".into(), record_id: "v1".into(),
    observation_time: "2026-01-02T21:00:00Z".into(),
    available_at: "2026-01-05T15:00:00Z".into(),
    revision: 1, value: 96.0, extra: Default::default(),
};
let rows = [row];
let decision = "2026-01-03T21:00:00Z";
assert!(as_of_snapshot(&rows, decision, None)?.is_empty());
assert_eq!(leakage_audit(&rows, decision, None)?[0].record.record_id, "v1");
# Ok::<(), tfb_market_data::Error>(())
```

## Eight algorithms

| Operation | Rust entry point | Contract |
|---|---|---|
| Time bars | `time_bars` | One symbol and currency per tape. Use UTC with milliseconds and explicit session anchors. Right endpoints enter the next interval. Empty buckets are counted and omitted. |
| Volume bars | `volume_bars` | Whole executions including overshoot. Never carry across sessions. |
| OHLC validation | `validate_bars` | Raw JSON objects in `Fields`. Scale prices by multiplication. Flag violations beyond tick tolerance and floating-point slack. Preserve the raw input. |
| Stale quotes | `detect_stale_quotes` or `StaleQuoteDetector::process` | One ordered feed per detector. Age, latency and heartbeat use strict limits. Unchanged time uses an inclusive limit. |
| Trade lifecycle | `resolve_trades` | Raw `Fields` rows. Source sequence controls corrections and terminal states. Invalid or ambiguous events remain in the audit. Use IDs without the `&#124;` separator. |
| Missing bars | `diagnose_gap` | Typed evidence with required IDs. Session and halt evidence precede transport and activity. |
| Point in time | `as_of_snapshot` and `leakage_audit` | Latest eligible observation per entity and feature. Valid time defaults to knowledge time. Both cutoffs are inclusive. |
| Adjustment changes | `detect_adjustment_basis_drift` | Compare overlapping dates, accounting for corporate actions newly available between snapshots. |

A time bar ends at its exclusive boundary. A volume bar ends at its last execution time. Both round emitted prices and totals to eight decimal places. Supply complete chronological tapes and unique trade IDs. Session changes flush partial bars by default. Pass `close_partial = false` to discard an open final bar in each session.

Timestamp calculations use millisecond precision and require an explicit offset. Use normalized IDs and keep extra metadata names distinct from output fields. For raw fields, use `serde_json::from_str::<Vec<Fields>>` with the `serde_json` crate in your application. The lifecycle policy is synthetic. Validate venue-specific rules separately.

[Worked examples and compatibility notes](https://github.com/IslamBaraka90/fintech-algorithms-rs/blob/main/docs/ALGORITHMS.md).
