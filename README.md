# The Fintech Builder · Rust

[![Rust checks](https://github.com/IslamBaraka90/fintech-algorithms-rs/actions/workflows/ci.yml/badge.svg)](https://github.com/IslamBaraka90/fintech-algorithms-rs/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-257766)](LICENSE)

**Rust libraries for market data, technical analysis and reproducible research.** Trace a corrected price from its original timestamp to its effect on a signal. Each package can be added separately. All calculations, tests and examples run in Rust.

| Package | What you get | API reference | Examples |
|---|---|---|---|
| [tfb-backtest](https://crates.io/crates/tfb-backtest) | Next-open replay, integer costs, portfolio accounting and reproducibility checks | [docs.rs](https://docs.rs/tfb-backtest/latest/tfb_backtest/) | [Guide](crates/tfb-backtest/README.md) |
| [tfb-validation](https://crates.io/crates/tfb-validation) | Time-series validation, purging, embargoes and look-ahead audits | [docs.rs](https://docs.rs/tfb-validation/latest/tfb_validation/) | [Guide](crates/tfb-validation/README.md) |
| [tfb-performance](https://crates.io/crates/tfb-performance) | Simple and compounded returns, volatility and drawdowns | [docs.rs](https://docs.rs/tfb-performance/latest/tfb_performance/) | [Guide](crates/tfb-performance/README.md) |
| [tfb-actions](https://crates.io/crates/tfb-actions) | Split and dividend adjustments, historical constituents and event reconciliation | [docs.rs](https://docs.rs/tfb-actions/latest/tfb_actions/) | [Guide](crates/tfb-actions/README.md) |
| [tfb-ta](https://crates.io/crates/tfb-ta) | Candlestick patterns, confirmed pivots and rolling support and resistance | [docs.rs](https://docs.rs/tfb-ta/latest/tfb_ta/) | [Guide](crates/tfb-ta/README.md) |
| [tfb-types](https://crates.io/crates/tfb-types) | Instrument and series identity, price basis, timestamps, trades, quotes, bars and errors | [docs.rs](https://docs.rs/tfb-types/latest/tfb_types/) | [Checked inputs](crates/tfb-types/README.md#validate-inputs) |
| [tfb-market-data](https://crates.io/crates/tfb-market-data) | Eight algorithms for bars, data quality, revisions and corporate actions | [docs.rs](https://docs.rs/tfb-market-data/latest/tfb_market_data/) | [Market data guide](crates/tfb-market-data/README.md) |
| [tfb-indicators](https://crates.io/crates/tfb-indicators) | Eight indicators with aligned batch results and resettable streams | [docs.rs](https://docs.rs/tfb-indicators/latest/tfb_indicators/) | [Indicator conventions](crates/tfb-indicators/README.md#conventions) |

## Run the three-day replay

Install [Rust](https://rustup.rs/) and Git. From a terminal run

```sh
git clone https://github.com/IslamBaraka90/fintech-algorithms-rs.git
cd fintech-algorithms-rs
cargo run --locked -p tfb-verification
```

A synthetic rule checks whether the third close exceeds the three-day average. A correction to day two arrives on day five.

| Information used | Three closes | SMA | Hypothetical day-four decision |
|---|---|---:|---|
| Available on day three | 100, 105, 101 | 102 | No order |
| Revised history on day five | 100, 96, 101 | 99 | Order at 102 |

The second row uses future information. [Read the Rust replay](verification/src/main.rs) to see how the two timestamps prevent this. The example is educational. It simulates a single decision and sends no orders.

## Run all eight packages together

```sh
cargo run --locked -p tfb-verification --example research
```

The [research replay](verification/examples/research.rs) puts five historical closes on a common split basis. A doji and a three-period average trigger a synthetic order. The simulator buys two shares at 105 cents, sells at 108, and records the late correction after the exit. The ending balance is 1,006 cents from 1,000 with zero costs. The timing and account checks run with the example.

The [catalog](docs/ALGORITHMS.md) covers 36 existing algorithms with 2,262 reference cases. The simulator adds a new execution model with separate accounting and causality tests.

## Try an individual lesson

Each of the [36 runnable programs](verification/lessons) fits into `src/main.rs` in a new Cargo project. The [catalog](docs/ALGORITHMS.md) maps lesson names to functions. For example, `sma` uses `tfb-indicators`. When a program uses `serde_json` to read structured inputs, also run `cargo add serde_json`. The suite runs in CI with `cargo test -p tfb-verification --test lessons`.

## Add a package to your own Rust project

From the directory containing your project's `Cargo.toml`, choose the packages you need.

```sh
cargo add tfb-ta
cargo add tfb-actions
cargo add tfb-performance
cargo add tfb-validation
cargo add tfb-backtest
cargo add tfb-indicators
cargo add tfb-market-data
cargo add tfb-types
```

Use Rust 1.85 or later. Shared price types are in `tfb-types`. Add it directly when importing it by name. Commit your application's `Cargo.lock` to keep the same dependency versions across builds.

```rust
use tfb_indicators::sma;

fn main() -> Result<(), tfb_indicators::Error> {
    let output = sma(&[100.0, 105.0, 101.0], 3)?;
    assert_eq!(output, [None, None, Some(102.0)]);
    Ok(())
}
```

## Verify the implementation

```sh
cargo test --workspace --locked
cargo test --locked -p tfb-verification
cargo doc --no-deps --locked -p tfb-market-data --open
```

The private workspace member, `tfb-verification`, holds the replay and cross-language fixtures. It is private to the build and cannot be published to the registry. The public libraries contain only Rust code and their own tests, examples and documentation.

- [Algorithms, article links and compatibility boundaries](docs/ALGORITHMS.md)
- [Reference case provenance](verification/README.md)
- [First release on crates.io and documentation sharing](docs/PUBLISHING.md)
- [Contributing](CONTRIBUTING.md) · [Changelog](CHANGELOG.md) · [MIT license](LICENSE)

Built for [The Fintech Builder](https://thefintechbuilder.com). The data is synthetic. The trade policy and indicator conventions are explicit so that results can be checked against other implementations.
