# Rust algorithm catalog

Each article links to the corresponding lesson at The Fintech Builder. Each case count links to the captured inputs and full reference outputs. [Verification method](../verification/README.md) · [Quickstart](../README.md)

## Market data

[tfb-market-data usage and examples](../crates/tfb-market-data/README.md)

| Topic | Article | Rust call | Cases | Rule to check |
|---|---|---|---:|---|
| D01-F01-A01 | [Time bars](https://thefintechbuilder.com/market-data-engineering/bar-construction/time-bars/) | `time_bars` | [3](../verification/vectors/D01-F01-A01.jsonl) | Use UTC timestamps with milliseconds. At exactly 09:31:00.000, a new one-minute interval begins. |
| D01-F01-A03 | [Volume bars](https://thefintechbuilder.com/market-data-engineering/bar-construction/volume-bars/) | `volume_bars` | [3](../verification/vectors/D01-F01-A03.jsonl) | With target 100, trades of 75 and 35 emit one bar of 110. |
| D01-F02-A01 | [OHLC consistency](https://thefintechbuilder.com/market-data-engineering/cleaning-and-validation/ohlc-consistency-validator/) | `validate_bars` | [2](../verification/vectors/D01-F02-A01.jsonl) | Multiply by price scale before checking whether high and low enclose the body. |
| D01-F02-A04 | [Stale quotes](https://thefintechbuilder.com/market-data-engineering/cleaning-and-validation/stale-quote-detector/) | `detect_stale_quotes` | [1](../verification/vectors/D01-F02-A04.jsonl) | Verify source clocks. Use heartbeats for connectivity and quote changes for business freshness. |
| D01-F02-A05 | [Duplicate trades](https://thefintechbuilder.com/market-data-engineering/cleaning-and-validation/duplicate-trade-resolver/) | `resolve_trades` | [1](../verification/vectors/D01-F02-A05.jsonl) | Quarantine conflicting IDs and source sequence numbers before applying the eligible events. |
| D01-F04-A01 | [Missing bars](https://thefintechbuilder.com/market-data-engineering/data-quality/missing-bar-gap-classifier/) | `diagnose_gap` | [15](../verification/vectors/D01-F04-A01.jsonl) | An official closure takes precedence over a feed outage. Unknown evidence stays unknown. |
| D01-F04-A05 | [Point-in-time availability](https://thefintechbuilder.com/market-data-engineering/data-quality/point-in-time-availability-guard/) | `as_of_snapshot` | [4](../verification/vectors/D01-F04-A05.jsonl) | Restrict observation time and availability separately. Use leakage_audit to see excluded revisions. |
| D01-F04-A06 | [Adjustment basis drift](https://thefintechbuilder.com/market-data-engineering/data-quality/provider-adjustment-basis-drift-detector/) | `detect_adjustment_basis_drift` | [2](../verification/vectors/D01-F04-A06.jsonl) | Compare absolute log residuals in basis points after eligible actions. |

## Indicators

[tfb-indicators usage and examples](../crates/tfb-indicators/README.md)

| Topic | Article | Rust call | Cases | Rule to check |
|---|---|---|---:|---|
| D07-F01-A01 | [Simple moving average](https://thefintechbuilder.com/technical-indicators/trend-smoothing/sma/) | `sma` | [4](../verification/vectors/D07-F01-A01.jsonl) | Sum the last n values, including the observation at the output index. |
| D07-F01-A02 | [Exponential moving average](https://thefintechbuilder.com/technical-indicators/trend-smoothing/ema/) | `ema` | [4](../verification/vectors/D07-F01-A02.jsonl) | Seed with the first n observations. Apply weight 2 / (n + 1). |
| D07-F01-A04 | [Wilder moving average](https://thefintechbuilder.com/technical-indicators/trend-smoothing/wilder-rma/) | `rma` | [4](../verification/vectors/D07-F01-A04.jsonl) | Seed with the first n observations. Apply weight 1 / n. |
| D07-F02-A01 | [MACD](https://thefintechbuilder.com/technical-indicators/trend-systems/macd/) | `macd` | [4](../verification/vectors/D07-F02-A01.jsonl) | Compute the signal EMA from available spreads only. |
| D07-F03-A01 | [Relative Strength Index](https://thefintechbuilder.com/technical-indicators/momentum/rsi/) | `rsi` | [15](../verification/vectors/D07-F03-A01.jsonl) | Use n actual changes. The flat, gain-only and loss-only values are 50, 100 and 0. |
| D07-F04-A01 | [True range](https://thefintechbuilder.com/technical-indicators/volatility-and-channels/true-range/) | `true_range` | [7](../verification/vectors/D07-F04-A01.jsonl) | The first range is high minus low. Later ranges account for the prior close. |
| D07-F04-A02 | [Average true range](https://thefintechbuilder.com/technical-indicators/volatility-and-channels/atr/) | `atr` | [9](../verification/vectors/D07-F04-A02.jsonl) | Seed with n true ranges, then add (range − prior ATR) / n. |
| D07-F04-A03 | [Bollinger Bands](https://thefintechbuilder.com/technical-indicators/volatility-and-channels/bollinger-bands/) | `bollinger_bands` | [9](../verification/vectors/D07-F04-A03.jsonl) | Use the population standard deviation. Keep %B absent for zero width. |

## [tfb-ta](../crates/tfb-ta/README.md)

| Topic | Lesson | Rust function | Cases |
|---|---|---|---:|
| D06-F02-A01 | [doji](https://thefintechbuilder.com/price-action-and-candlesticks/single-candle-patterns/doji/) | `doji` | [428](../verification/vectors/D06-F02-A01.jsonl) |
| D06-F02-A06 | [hammer](https://thefintechbuilder.com/price-action-and-candlesticks/single-candle-patterns/hammer/) | `hammer` | [428](../verification/vectors/D06-F02-A06.jsonl) |
| D06-F03-A01 | [bullish engulfing](https://thefintechbuilder.com/price-action-and-candlesticks/two-candle-patterns/bullish-engulfing/) | `bullish_engulfing` | [428](../verification/vectors/D06-F03-A01.jsonl) |
| D06-F03-A02 | [bearish engulfing](https://thefintechbuilder.com/price-action-and-candlesticks/two-candle-patterns/bearish-engulfing/) | `bearish_engulfing` | [428](../verification/vectors/D06-F03-A02.jsonl) |
| D08-F01-A01 | [causal pivot detection](https://thefintechbuilder.com/geometric-chart-patterns/pivots-and-levels/causal-pivot-detection/) | `detect_causal_pivots` | [9](../verification/vectors/D08-F01-A01.jsonl) |
| D08-F01-A10 | [rolling support and resistance](https://thefintechbuilder.com/geometric-chart-patterns/pivots-and-levels/rolling-support-and-resistance/) | `rolling_support_and_resistance` | [10](../verification/vectors/D08-F01-A10.jsonl) |

## [tfb-actions](../crates/tfb-actions/README.md)

| Topic | Lesson | Rust function | Cases |
|---|---|---|---:|
| D02-F01-A01 | [backward split adjustment](https://thefintechbuilder.com/corporate-actions-and-security-master-data/adjustment-factors/backward-split-adjustment/) | `backward_split_adjustment` | [13](../verification/vectors/D02-F01-A01.jsonl) |
| D02-F01-A03 | [cash dividend total return adjustment](https://thefintechbuilder.com/corporate-actions-and-security-master-data/adjustment-factors/cash-dividend-total-return-adjustment/) | `cash_dividend_adjustment` | [20](../verification/vectors/D02-F01-A03.jsonl) |
| D02-F04-A01 | [historical constituent reconstruction](https://thefintechbuilder.com/corporate-actions-and-security-master-data/point-in-time-universe/historical-constituent-reconstruction/) | `historical_constituents` | [6](../verification/vectors/D02-F04-A01.jsonl) |
| D02-F04-A05 | [corporate action status and effective date reconciliation](https://thefintechbuilder.com/corporate-actions-and-security-master-data/point-in-time-universe/corporate-action-status-and-effective-date-reconciliation/) | `reconcile_corporate_action` | [92](../verification/vectors/D02-F04-A05.jsonl) |

## [tfb-performance](../crates/tfb-performance/README.md)

| Topic | Lesson | Rust function | Cases |
|---|---|---|---:|
| D00-F02-A06 | [simple return](https://thefintechbuilder.com/financial-mathematics-statistics-and-data-foundations/financial-arithmetic-time-value-and-returns/simple-return/) | `simple_return` | [21](../verification/vectors/D00-F02-A06.jsonl) |
| D00-F02-A08 | [holding period return](https://thefintechbuilder.com/financial-mathematics-statistics-and-data-foundations/financial-arithmetic-time-value-and-returns/holding-period-return/) | `holding_period_return` | [15](../verification/vectors/D00-F02-A08.jsonl) |
| D00-F11-A01 | [volatility and annualized volatility](https://thefintechbuilder.com/financial-mathematics-statistics-and-data-foundations/financial-risk-and-performance-statistics/volatility-and-annualized-volatility/) | `volatility` | [20](../verification/vectors/D00-F11-A01.jsonl) |
| D00-F11-A03 | [drawdown and maximum drawdown](https://thefintechbuilder.com/financial-mathematics-statistics-and-data-foundations/financial-risk-and-performance-statistics/drawdown-and-maximum-drawdown/) | `drawdown` | [20](../verification/vectors/D00-F11-A03.jsonl) |

## [tfb-validation](../crates/tfb-validation/README.md)

| Topic | Lesson | Rust function | Cases |
|---|---|---|---:|
| D40-F01-A01 | [expanding window backtest](https://thefintechbuilder.com/model-validation-and-backtesting/time-aware-validation/expanding-window-backtest/) | `expanding_backtest` | [39](../verification/vectors/D40-F01-A01.jsonl) |
| D40-F01-A02 | [rolling window backtest](https://thefintechbuilder.com/model-validation-and-backtesting/time-aware-validation/rolling-window-backtest/) | `rolling_backtest` | [36](../verification/vectors/D40-F01-A02.jsonl) |
| D40-F01-A03 | [walk forward optimization](https://thefintechbuilder.com/model-validation-and-backtesting/time-aware-validation/walk-forward-optimization/) | `walk_forward` | [41](../verification/vectors/D40-F01-A03.jsonl) |
| D40-F01-A04 | [purged k fold cross validation](https://thefintechbuilder.com/model-validation-and-backtesting/time-aware-validation/purged-k-fold-cross-validation/) | `purged_folds` | [37](../verification/vectors/D40-F01-A04.jsonl) |
| D40-F01-A06 | [embargo](https://thefintechbuilder.com/model-validation-and-backtesting/time-aware-validation/embargo/) | `audit_embargo` | [43](../verification/vectors/D40-F01-A06.jsonl) |
| D40-F02-A01 | [look ahead bias test](https://thefintechbuilder.com/model-validation-and-backtesting/bias-controls/look-ahead-bias-test/) | `audit_look_ahead` | [41](../verification/vectors/D40-F02-A01.jsonl) |

## [tfb-backtest](../crates/tfb-backtest/README.md)

This Rust simulator is new. Its five responsibilities are ordered bar replay, next-open fills, fee and slippage modeling, cash and position accounting, and reproducibility checks. The [independent tests](../crates/tfb-backtest/tests/contracts.rs) include a second cash ledger, prefix comparisons at every close and a late correction that would otherwise invent a trade. See the [combined example](../verification/examples/research.rs) for an end-to-end run.

## Read a replay

Use `cargo run --locked -p tfb-verification`. [Source](../verification/src/main.rs)

1. Hold the knowledge cutoff fixed at day three and ask for a snapshot at each of the first three valid dates. The snapshot returns one winner per entity and feature. Verify its observation date to detect a missing day.
2. The day-two close of 105 is visible. The revised close of 96 only arrives on day five. The audit flags this unavailable revision.
3. The three-day SMA is (100 + 105 + 101) / 3 = 102. The final close of 101 does not exceed it.
4. Move the knowledge cutoff to day five. The revised history gives (100 + 96 + 101) / 3 = 99. Using that history for a day-four execution would introduce look-ahead bias.

## Input and interoperability details

- `tfb-types` holds [shared types](../crates/tfb-types/README.md). Use `SeriesKey::check_compatible` before combining units, instruments or price bases. The raw numeric routines do not infer metadata.
- Public Rust names use snake case. Serde keeps reference field casing for the supported wire types. Raw OHLC and trade-lifecycle inputs use JSON object maps to retain invalid fields and provider metadata. Omitted optional quote fields serialize as absent. Avoid collisions between provider metadata and diagnostic fields.
- Scalar indicators return aligned optional values. MACD, ranges, ATR and bands return one struct per row. The parity harness converts these to the reference column layout. RSI returns its vector directly.
- Use RFC 3339 instants with explicit offsets and four-digit calendar years. UTC time bars require exactly three fractional digits and a final Z. UTC volume tapes require a final Z. Fractional seconds beyond millisecond precision are truncated. Supply valid calendar dates, avoid leap seconds, and use whole milliseconds for bucket widths.
- IDs are sorted in Rust string order, independent of system locale. The JavaScript source uses locale collation in some tie breaks. Prefer consistently cased, fixed-width ASCII IDs without separators. Mixed-case or non-ASCII identifiers can sort differently. Integer sizes, sequences and revisions should stay inside the exact JavaScript integer range for cross-language use.
- The numeric contract uses finite binary64 inputs. Rust returns errors on unsupported arithmetic overflow in indicators. Batch routines keep the observation index for ordinary row errors. Trade resolution records validation failures in the audit. The trade policy follows the synthetic reference and needs venue review before live use.

## Cost and state

SMA keeps a rolling window. Bands retain a window and recompute mean and population variance in two passes, O(n) per update for window size n. Other indicators use constant memory and constant work per price. Bar constructors check the whole tape, including trade ID uniqueness. Quote detection supports incremental processing. Snapshots select winners in one pass using an ordered map. Drift detection examines eligible actions for each shared date. Trade resolution collects the entire event history to quarantine conflicting variants before application.
