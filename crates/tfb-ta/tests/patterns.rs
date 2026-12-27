//! Independent boundaries and prefix invariants.
use tfb_ta::*;
fn candle(open: f64, close: f64) -> Ohlc {
    Ohlc {
        open,
        close,
        high: open.max(close) + 1.,
        low: open.min(close) - 1.,
    }
}
fn ctx(trend: Trend) -> Context {
    Context {
        prior_bodies: vec![2.; 10],
        prior_ranges: vec![5.; 10],
        trend_context: trend,
        tick_size: 0.1,
    }
}
#[test]
fn tick_floor_warmup_and_last_ten() {
    let mut input = SingleCandle {
        current: candle(1., 1.5),
        context: ctx(Trend::Sideways),
    };
    assert!(doji(&input).unwrap().matched);
    input.current.close += 0.01;
    assert!(!doji(&input).unwrap().matched);
    input.context.prior_ranges.splice(0..0, vec![20.; 30]);
    input.context.prior_bodies.splice(0..0, vec![12.; 30]);
    let result = doji(&input).unwrap();
    assert_eq!(result.range_scale, Some(5.));
    assert_eq!(result.history_count, 10);
    input.context.prior_ranges.truncate(4);
    input.context.prior_bodies.truncate(4);
    let h = hammer(&input).unwrap();
    assert_eq!(h.state, PatternState::Warmup);
    assert_eq!(h.failed_checks, ["minimum_history"]);
    assert_eq!(h.required_context, None);
    input.current = Ohlc {
        open: 1.,
        high: 1.,
        low: 1.,
        close: 1.,
    };
    input.context = Context::from_bars(&[input.current; 5], Trend::Sideways, 0.25).unwrap();
    assert_eq!(doji(&input).unwrap().geometry_score, 1.);
    assert_eq!(hammer(&input).unwrap().geometry_score, 0.);
}
#[test]
fn shape_and_trend_are_separate() {
    let mut x = SingleCandle {
        current: Ohlc {
            open: 5.,
            high: 6.25,
            low: 3.,
            close: 6.,
        },
        context: ctx(Trend::Uptrend),
    };
    let r = hammer(&x).unwrap();
    assert_eq!(r.state, PatternState::WrongContext);
    assert!(r.failed_checks.is_empty());
    assert!(!r.matched);
    x.context.trend_context = Trend::Downtrend;
    assert!(hammer(&x).unwrap().matched);
    x.current.low = 3.01;
    assert_eq!(hammer(&x).unwrap().failed_checks, ["long_lower_shadow"]);
}
#[test]
fn inclusive_edges_and_strict_width() {
    for bullish in [true, false] {
        let mut pair = CandlePair {
            first: if bullish {
                candle(4., 2.)
            } else {
                candle(2., 4.)
            },
            second: if bullish {
                candle(2., 4.)
            } else {
                candle(4., 2.)
            },
            context: ctx(if bullish {
                Trend::Downtrend
            } else {
                Trend::Uptrend
            }),
            price_tolerance_ticks: 100.,
        };
        let run = if bullish {
            bullish_engulfing
        } else {
            bearish_engulfing
        };
        assert_eq!(
            run(&pair).unwrap().pattern.failed_checks,
            ["strictly_larger_body"]
        );
        pair.second = if bullish {
            candle(2., 5.)
        } else {
            candle(4., 1.)
        };
        assert!(run(&pair).unwrap().pattern.matched);
        pair.second.open += if bullish { 0.01 } else { -0.01 };
        assert!(!run(&pair).unwrap().pattern.matched);
        pair.context.prior_bodies.clear();
        pair.context.prior_ranges.clear();
        let warm = run(&pair).unwrap();
        assert_eq!(warm.pattern.state, PatternState::Warmup);
        assert!(warm.bounds.is_none());
        pair.price_tolerance_ticks = -1.;
        assert!(run(&pair).is_err());
    }
}
#[test]
fn candles_invalid_and_stream_reset() {
    let mut x = SingleCandle {
        current: candle(1., 2.),
        context: ctx(Trend::Uptrend),
    };
    x.context.prior_bodies[0] = 6.;
    assert!(doji(&x).is_err());
    x.context.prior_bodies[0] = f64::NAN;
    assert!(hammer(&x).is_err());
    x.context.prior_bodies.pop();
    assert!(hammer(&x).is_err());
    assert!(CandleScanner::new(0.).is_err());
    let mut series = vec![(candle(1., 3.), Trend::Sideways); 18];
    series.push((candle(4., 2.), Trend::Downtrend));
    series.push((candle(1., 5.), Trend::Uptrend));
    let batch = scan_candles(&series, 0.5).unwrap();
    assert!(
        batch
            .last()
            .unwrap()
            .bullish
            .as_ref()
            .unwrap()
            .pattern
            .matched
    );
    let mut live = CandleScanner::new(0.5).unwrap();
    for _ in 0..2 {
        for (i, &(c, t)) in series.iter().enumerate() {
            assert!(live.update(Ohlc { high: 0., ..c }, t).is_err());
            let row = live.update(c, t).unwrap();
            assert_eq!(row, batch[i]);
            assert_eq!(row.doji.history_count, i.min(10));
            if let Some(pair) = row.bullish {
                assert_eq!(pair.pattern.history_count, (i - 1).min(10));
            }
        }
        live.reset();
    }
}
fn bars() -> Vec<PivotBar> {
    [(3., 1.), (5., 0.), (5., 0.), (3., 1.), (6., 2.), (4., 2.)]
        .iter()
        .enumerate()
        .map(|(i, &(high, low))| PivotBar {
            timestamp: i.to_string(),
            prices: Hlc::new(high, low, 2.).unwrap(),
        })
        .collect()
}
#[test]
fn plateau_and_outside_bar_confirm_once() {
    let data = bars();
    let out = detect_causal_pivots(&data, 1, 1, 0.).unwrap();
    assert_eq!(out.len(), 3);
    assert_eq!(out[0].kind, PivotKind::High);
    assert_eq!(out[1].kind, PivotKind::Low);
    assert_eq!(out[0].times(&data), Some(("1", "2")));
    assert_eq!(out[1].separation, 0.);
    assert_eq!(detect_causal_pivots(&data, 1, 1, 2.).unwrap(), out[2..]);
    assert!(detect_causal_pivots(&data, 1, 1, 2.1).unwrap().is_empty());
    assert!(PivotDetector::new(0, 1, 0.).is_err());
    assert!(PivotDetector::new(1, 1, -1.).is_err());
    assert!(PivotDetector::new(usize::MAX, 1, 0.).is_err());
    assert!(detect_causal_pivots(&[], 1, 1, 0.).is_err());
}
#[test]
fn pivot_confirmations_are_prefix_stable() {
    let data = bars();
    let out = detect_causal_pivots(&data, 1, 1, 0.).unwrap();
    let mut stream = PivotDetector::new(1, 1, 0.).unwrap();
    for _ in 0..2 {
        let mut seen = vec![];
        for (i, b) in data.iter().enumerate() {
            seen.extend(stream.update(b).unwrap());
            assert!(stream.update(b).is_err());
            assert_eq!(seen, detect_causal_pivots(&data[..=i], 1, 1, 0.).unwrap());
            assert_eq!(
                seen,
                out.iter()
                    .filter(|p| p.confirmation_index <= i)
                    .cloned()
                    .collect::<Vec<_>>()
            );
        }
        stream.reset();
    }
}
#[test]
fn levels_match_naive_windows_and_exclude_current() {
    let mut input = LevelInput {
        bars: vec![],
        parameters: Default::default(),
    };
    for i in 0..100 {
        input.bars.push(LevelBar {
            timestamp: format!("{i:03}"),
            prices: candle((i * 7 % 13) as f64, (i * 3 % 11) as f64),
            volume: 1.,
            basis: "raw".into(),
            benchmark: None,
        })
    }
    for period in [2, 5, 20, 101] {
        input.parameters.period = Some(period);
        let report = rolling_support_and_resistance(&input).unwrap();
        assert_eq!(report.ready_at, (period < 100).then_some(period));
        let mut state = RollingLevels::new(period).unwrap();
        for (i, b) in input.bars.iter().enumerate() {
            let actual = state.update(b).unwrap();
            assert_eq!(actual.support, report.series.support[i]);
            assert_eq!(actual.resistance, report.series.resistance[i]);
            if i >= period {
                let w = &input.bars[i - period..i];
                assert_eq!(
                    actual.support,
                    w.iter().map(|x| x.prices.low).reduce(f64::min)
                );
                assert_eq!(
                    actual.resistance,
                    w.iter().map(|x| x.prices.high).reduce(f64::max)
                );
            } else {
                assert_eq!(actual, Levels::default());
            }
            assert!(state.update(b).is_err());
        }
        state.reset();
        assert_eq!(state.update(&input.bars[0]).unwrap(), Levels::default());
    }
    let mut b = input.bars[1].clone();
    let mut q = RollingLevels::new(2).unwrap();
    q.update(&input.bars[0]).unwrap();
    b.basis = "split".into();
    assert!(q.update(&b).is_err());
    b.basis = "raw".into();
    b.volume = -1.;
    assert!(q.update(&b).is_err());
    b.volume = 0.;
    b.benchmark = Some(0.);
    assert!(q.update(&b).is_err());
    assert!(RollingLevels::new(1).is_err());
}
