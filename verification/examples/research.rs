//! Eight Rust crates, one synthetic decision. No data files or network required.
use tfb_actions::{SplitInput, backward_split_adjustment};
use tfb_backtest::{Bar, Config, Correction, Decision, View, replay};
use tfb_indicators::sma;
use tfb_market_data::{BitemporalRecord, as_of_snapshot};
use tfb_performance::{cumulative_return, maximum_drawdown};
use tfb_ta::{Context, SingleCandle, Trend, doji};
use tfb_types::Ohlc;
use tfb_validation::{Entry, Exit, Fact, LookAheadInput, Verdict, audit_look_ahead};

fn observation(day: u8) -> String {
    format!("2026-01-{day:02}T21:00:00Z")
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    // The split is known before the first decision. Earlier bars are warm-up only.
    let prior = backward_split_adjustment(&SplitInput {
        prices: vec![212., 210., 208., 206., 204., 104.],
        volumes: vec![10.; 6],
        event_index: 5,
        post_split_shares_per_pre_split_share: 2.,
    })?
    .adjusted_prices;
    let tape: Vec<_> = [(5, prior[4]), (8, 112.)]
        .into_iter()
        .map(|(received, value)| BitemporalRecord {
            entity: "SYNTH".into(),
            feature: "close".into(),
            observation_time: observation(5),
            available_at: observation(received),
            revision: u64::from(received != 5),
            value,
            record_id: format!("v{received}"),
            extra: Default::default(),
        })
        .collect();
    let snap = as_of_snapshot(&tape, &observation(6), Some(&observation(5)))?;
    assert_eq!(snap[0].value, 102.);
    let mut bars: Vec<_> = prior
        .iter()
        .enumerate()
        .map(|(i, &price)| Bar {
            open_at: 2 * i as u64 + 1,
            close_at: 2 * i as u64 + 2,
            open_cents: price as u64,
            close_cents: price as u64,
        })
        .collect();
    bars.extend([
        Bar {
            open_at: 13,
            close_at: 14,
            open_cents: 105,
            close_cents: 110,
        },
        Bar {
            open_at: 15,
            close_at: 16,
            open_cents: 108,
            close_cents: 109,
        },
    ]);
    let changes = [Correction {
        close_at: 10,
        available_at: 16,
        close_cents: 112,
    }];
    let strategy = |v: &View<'_>| match v.history.len() {
        6 => {
            let closes: Vec<_> = v.history.iter().map(|b| b.close_cents as f64).collect();
            let avg = sma(&closes, 3).unwrap()[5].unwrap();
            // These synthetic candles have a one-cent wick on each side.
            let candles: Vec<_> = closes
                .iter()
                .map(|&p| Ohlc {
                    open: p,
                    high: p + 1.,
                    low: p - 1.,
                    close: p,
                })
                .collect();
            let pattern = doji(&SingleCandle {
                context: Context::from_bars(&candles[..5], Trend::Downtrend, 1.).unwrap(),
                current: candles[5],
            })
            .unwrap();
            if pattern.matched && closes[5] > avg {
                Decision::Target(2)
            } else {
                Decision::Hold
            }
        }
        7 => Decision::Target(0),
        _ => Decision::Hold,
    };
    let run = replay(Config::new(1_000), &bars, &changes, strategy)?;
    run.audit()?;
    run.reproduce(strategy)?;
    let audit = audit_look_ahead(&LookAheadInput {
        decision: 12,
        delay: 0,
        facts: vec![Fact {
            id: "close".into(),
            observed: 12,
            public_at: 12,
            received: Some(12),
        }],
        entries: vec![Entry {
            id: "open".into(),
            cutoff: 13,
            at: 13,
            price: 105,
        }],
        exit: Exit { at: 15, price: 108 },
    })?;
    assert_eq!(audit.verdict, Verdict::Eligible);
    assert_eq!(run.records[6].execution.as_ref().unwrap().open_at, 13);
    let curve: Vec<_> = run.equity_curve().into_iter().map(|n| n as f64).collect();
    assert_eq!(cumulative_return(&curve)?, run.cumulative_return);
    assert_eq!(maximum_drawdown(&curve)?, run.maximum_drawdown);
    assert_eq!(run.records[7].equity_cents, 1006);
    println!(
        "Decision at 12, fill at 13, exit at 15, correction at 16. Equity in cents: {:?}",
        run.equity_curve()
    );
    Ok(())
}
