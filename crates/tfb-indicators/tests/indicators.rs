//! Hand calculations, prefix equivalence, rejection and restart tests.
use tfb_indicators::*;

#[test]
fn exact_seeds_and_distinct_weights() {
    let prices = [1., 3., 5., 9.];
    let start = [None, None, Some(3.)];
    assert_eq!(&sma(&prices, 3).unwrap()[..3], &start);
    assert_eq!(sma(&prices, 3).unwrap()[3], Some(17. / 3.));
    assert_eq!(ema(&prices, 3).unwrap()[3], Some(6.));
    assert_eq!(rma(&prices, 3).unwrap()[3], Some(5.));
    assert_eq!(ema(&prices, 5).unwrap(), vec![None; 4]);
    assert_eq!(alpha_from_span(1).unwrap(), 1.);
    for avg in [sma, ema, rma] {
        assert_eq!(avg(&prices, 1).unwrap(), prices.map(Some));
        assert_eq!(avg(&[], 2).unwrap(), vec![]);
        assert!(avg(&prices, 0).is_err());
        assert_eq!(avg(&[0., f64::NAN], 1).unwrap_err().index, Some(1));
    }
}
#[test]
fn other_ema_conventions() {
    assert_eq!(adjusted_ema(&[3., 6.], 3).unwrap(), [3., 5.]);
    assert_eq!(
        time_aware_ema(&[4., 8., 10.], &[0., 1., 2.], 1.).unwrap(),
        [4., 6., 9.]
    );
    for dt in [
        vec![],
        vec![1., 2.],
        vec![0., 0.],
        vec![0., -2.],
        vec![0., f64::NAN],
    ] {
        assert!(time_aware_ema(&[1., 2.], &dt, 1.).is_err());
    }
    assert!(time_aware_ema(&[], &[], 0.).is_err());
}
#[test]
fn signal_starts_at_first_spread() {
    let out = macd(&[1., 2., 3., 4.], 2, 3, 2).unwrap();
    assert_eq!(out[1].status, MacdStatus::WarmingPriceEmas);
    assert_eq!(out[2].status, MacdStatus::WarmingSignal);
    assert_eq!(out[2].macd, Some(0.5));
    assert_eq!(out[2].signal, None);
    assert_eq!(out[3].signal, Some(0.5));
    assert_eq!(out[3].histogram, Some(0.));
    assert_eq!(out[3].status, MacdStatus::Ready);
    assert!(macd(&[], 1, 2, 1).unwrap().is_empty());
    for (f, s, g) in [(0, 2, 1), (1, 1, 1), (2, 1, 1), (1, 2, 0)] {
        assert!(Macd::new(f, s, g).is_err())
    }
}
#[test]
fn rsi_counts_deltas_and_handles_one_sided_paths() {
    for (prices, last) in [
        ([3., 3., 3.], 50.),
        ([3., 4., 5.], 100.),
        ([3., 2., 1.], 0.),
        ([1., 3., 1.], 50.),
    ] {
        assert_eq!(rsi(&prices, 2).unwrap(), [None, None, Some(last)]);
    }
    assert_eq!(
        rsi(&[1., 1., 2., 2., 1.], 1).unwrap(),
        [None, Some(50.), Some(100.), Some(50.), Some(0.)]
    );
    assert!(rsi(&[], 14).is_err());
    assert!(Rsi::new(0).is_err());
}
#[test]
fn gap_direction_ties_and_atr_seed() {
    let (h, l, c) = ([10., 14., 9., 12.], [8., 12., 8., 8.], [10., 13., 8., 11.]);
    let tr = true_range(&h, &l, &c).unwrap();
    assert_eq!(tr[0].high_gap, None);
    assert_eq!(tr[0].low_gap, None);
    assert_eq!(
        tr.iter().map(|x| x.driver).collect::<Vec<_>>(),
        [
            Driver::HighLow,
            Driver::HighGap,
            Driver::LowGap,
            Driver::HighLow
        ]
    );
    let a = atr(&h, &l, &c, 2).unwrap();
    assert_eq!(
        a.iter().map(|x| x.atr).collect::<Vec<_>>(),
        [None, Some(3.), Some(4.), Some(4.)]
    );
    assert!(true_range(&[], &[], &[]).is_err());
    assert!(true_range(&h, &l, &c[..2]).is_err());
    assert!(atr(&h, &l, &c, 0).is_err());
    assert_eq!(atr(&[1.], &[0.], &[2.], 1).unwrap_err().index, Some(0));
}
#[test]
fn bands_population_width_and_unclipped_percent() {
    let out = bollinger_bands(&[2., 2., 4.], 2, 0.5).unwrap();
    assert_eq!(out[0], BandPoint::default());
    assert_eq!(out[1].middle, Some(2.));
    assert_eq!(out[1].percent_b, None);
    assert_eq!(out[2].stddev, Some(1.));
    assert_eq!(out[2].percent_b, Some(1.5));
    for bad in [0., -1., f64::NAN, f64::INFINITY] {
        assert!(BollingerBands::new(2, bad).is_err());
    }
    assert!(bollinger_bands(&[], 2, 2.).is_err());
    assert!(BollingerBands::new(0, 2.).is_err());
}
#[test]
fn every_prefix_stream_and_reset_agree() {
    let prices: Vec<_> = (0..65).map(|k| ((k * 37) % 23) as f64 / 3.).collect();
    let high: Vec<_> = prices.iter().map(|x| x + 1.).collect();
    let low: Vec<_> = prices.iter().map(|x| x - 1.).collect();
    macro_rules! check {
        ($init:expr,$batch:expr,$input:expr,$bad:expr) => {
            let mut state = $init;
            for _ in 0..2 {
                for (j, &x) in prices.iter().enumerate() {
                    let expected = $batch(j + 1);
                    assert!(state.update($bad).is_err());
                    assert_eq!(state.update($input(x)).unwrap(), expected[j]);
                }
                state.reset();
            }
        };
    }
    let scalar = |x: f64| x;
    let bar = |x: f64| Hlc::new(x + 1., x - 1., x).unwrap();
    let bad = Hlc {
        high: 1.,
        low: 2.,
        close: 1.,
    };
    for n in [1, 5, 25, 75] {
        check!(
            Sma::new(n).unwrap(),
            |k| sma(&prices[..k], n).unwrap(),
            scalar,
            f64::NAN
        );
        check!(
            Ema::new(n).unwrap(),
            |k| ema(&prices[..k], n).unwrap(),
            scalar,
            f64::INFINITY
        );
        check!(
            Rma::new(n).unwrap(),
            |k| rma(&prices[..k], n).unwrap(),
            scalar,
            f64::NAN
        );
        check!(
            Macd::new(n, n + 3, 3).unwrap(),
            |k| macd(&prices[..k], n, n + 3, 3).unwrap(),
            scalar,
            f64::NAN
        );
        check!(
            Rsi::new(n).unwrap(),
            |k| rsi(&prices[..k], n).unwrap(),
            scalar,
            f64::NAN
        );
        check!(
            BollingerBands::new(n, 2.).unwrap(),
            |k| bollinger_bands(&prices[..k], n, 2.).unwrap(),
            scalar,
            f64::NAN
        );
        check!(
            Atr::new(n).unwrap(),
            |k| atr(&high[..k], &low[..k], &prices[..k], n).unwrap(),
            bar,
            bad
        );
    }
    check!(
        TrueRange::default(),
        |k| true_range(&high[..k], &low[..k], &prices[..k]).unwrap(),
        bar,
        bad
    );
}
#[test]
fn arithmetic_overflow_does_not_poison_state() {
    let mut avg = Sma::new(2).unwrap();
    avg.update(f64::MAX).unwrap();
    assert!(avg.update(f64::MAX).is_err());
    assert_eq!(avg.update(-f64::MAX).unwrap(), Some(0.));
    let mut bands = BollingerBands::new(2, 2.).unwrap();
    bands.update(1.).unwrap();
    assert!(bands.update(f64::MAX).is_err());
    assert_eq!(bands.update(3.).unwrap().middle, Some(2.));
}
