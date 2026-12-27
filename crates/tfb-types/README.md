# tfb-types

Shared price, trade and bar types with validation for The Fintech Builder.

[crates.io](https://crates.io/crates/tfb-types) · [API reference](https://docs.rs/tfb-types/latest/tfb_types/) · [Source](https://github.com/IslamBaraka90/fintech-algorithms-rs/tree/main/crates/tfb-types)

## Install

```sh
cargo add tfb-types
```

Rust 1.85 or later. Cargo uses `tfb_types` as the Rust import name. The library is written in safe Rust.

## Validate inputs

```rust
use tfb_types::{Hlc, InstrumentId, Quote, SeriesKey};

let prices = Hlc::new(103.0, 99.0, 101.0)?;
assert!(Hlc::new(103.0, 99.0, 105.0).is_err());
let quote = Quote::new(100.5, 101.0)?;
assert_eq!(quote.ask() - quote.bid(), 0.5);
let raw = SeriesKey {
    instrument_id: InstrumentId::new("demo:42")?,
    currency: "USD".into(),
    unit: "dollars per share".into(),
    basis_id: "raw".into(),
};
let split = SeriesKey { basis_id: "split-v1".into(), ..raw.clone() };
assert!(raw.check_compatible(&split).is_err());
# Ok::<(), tfb_types::Error>(())
```

- `Trade` represents one execution. Call `validate` to check required fields and positive price and volume. Bar constructors additionally validate ordering and time.
- `Quote` stores two positive sides and serializes as `[bid, ask]`. A crossed quote can be observed. The consumer chooses its crossing policy.
- `Ohlc` and `Bar` carry source prices and aggregates. `Hlc::validate` checks the close against the high and low. Public fields support raw data ingestion.
- `ObservationTimes` separates observation and availability. `visible_at` compares inclusive Unix millisecond cutoffs.
- `Error` includes a field, reason and optional zero-based row. The calculations use finite `f64` values. For exact cash accounting use an appropriate fixed-point ledger.

The only direct runtime dependency is Serde. [Repository and examples](https://github.com/IslamBaraka90/fintech-algorithms-rs).
