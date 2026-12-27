//! Tape validation, bar boundaries, eight-place rounding and OHLC checks.
use serde_json::json;
use tfb_market_data::*;

fn trade(id: &str, ts: &str, q: f64) -> Trade {
    Trade {
        trade_id: id.into(),
        session: "S".into(),
        timestamp: format!("2026-01-01T{ts}Z"),
        volume: q,
        price: 5.,
        symbol: "ABC".into(),
        currency: "USD".into(),
        sequence: None,
    }
}
fn config() -> TimeBarConfig {
    TimeBarConfig::new(
        60.,
        [
            ("S".into(), "2026-01-01T09:00:00.000Z".into()),
            ("T".into(), "2026-01-01T10:00:00.000Z".into()),
        ]
        .into(),
    )
}
#[test]
fn intervals_omit_gaps_and_flush_at_session_changes() {
    let mut rows = [
        trade("a", "09:01:59.999", 1.),
        trade("b", "09:02:00.000", 2.),
        trade("c", "09:05:00.000", 3.),
        trade("d", "10:02:00.000", 4.),
    ];
    rows[3].session = "T".into();
    let mut cfg = config();
    let out = time_bars(&rows, &cfg).unwrap();
    assert_eq!(
        out.iter()
            .map(|x| x.empty_intervals_before)
            .collect::<Vec<_>>(),
        [1, 0, 2, 2]
    );
    assert_eq!(out[0].bar.end_time, out[1].bar.start_time);
    assert_eq!(out[2].bar.close_reason, CloseReason::SessionEnd);
    assert_eq!(out[3].bar.close_reason, CloseReason::StreamEnd);
    cfg.close_partial = false;
    assert_eq!(time_bars(&rows, &cfg).unwrap(), out[..2]);
    assert!(time_bars(&[], &cfg).unwrap().is_empty());
}
#[test]
fn sequence_ties_apply_only_to_time_bars() {
    let mut rows = [
        trade("a", "09:00:00.000", 1.),
        trade("b", "09:00:00.000", 1.),
    ];
    assert!(time_bars(&rows, &config()).is_err());
    assert_eq!(
        volume_bars(&rows, &VolumeBarConfig::new(2.)).unwrap().len(),
        1
    );
    rows[0].sequence = Some(2);
    rows[1].sequence = Some(2);
    assert!(time_bars(&rows, &config()).is_err());
    rows[1].sequence = Some(3);
    assert_eq!(time_bars(&rows, &config()).unwrap()[0].bar.tick_count, 2);
}
#[test]
fn trade_overshoot_and_partial_volume_are_not_carried() {
    let mut rows = [
        trade("a", "09:00:00", 4.),
        trade("b", "09:00:01", 9.),
        trade("c", "09:00:02", 7.),
        trade("d", "10:00:01", 8.),
    ];
    rows[1].price = 7.;
    rows[3].session = "T".into();
    let mut cfg = VolumeBarConfig::new(10.);
    let out = volume_bars(&rows, &cfg).unwrap();
    assert_eq!(
        out.iter().map(|x| x.volume).collect::<Vec<_>>(),
        [13., 7., 8.]
    );
    assert_eq!(out[0].dollar_value, 83.);
    assert_eq!(out[0].prices.high, 7.);
    assert_eq!(out[0].close_reason, CloseReason::Threshold);
    assert_eq!(out[1].close_reason, CloseReason::SessionEnd);
    cfg.close_partial = false;
    assert_eq!(volume_bars(&rows, &cfg).unwrap(), out[..1]);
    assert!(time_bars(&rows, &config()).is_err());
}
#[test]
fn decimal_half_steps_round_up() {
    let mut row = trade("one", "09:00:00.000", 1.);
    row.price = 1. / 512.;
    let out = volume_bars(&[row], &VolumeBarConfig::new(1.)).unwrap();
    assert_eq!(out[0].prices.open, 0.00195313);
}
#[test]
fn invalid_tapes_are_rejected_before_aggregation() {
    let valid = [
        trade("a", "09:00:00.000", 1.),
        trade("b", "09:30:01.000", 1.),
        trade("c", "10:00:02.000", 1.),
    ];
    for case in 0..8 {
        let mut rows = valid.clone();
        match case {
            0 => rows[1].trade_id = "a".into(),
            1 => rows[1].currency = "CAD".into(),
            2 => rows[1].symbol = "XYZ".into(),
            3 => rows[1].volume = f64::INFINITY,
            4 => rows[1].price = 0.,
            5 => rows[1].session = "T".into(),
            6 => rows[1].timestamp = "invalid".into(),
            _ => rows.swap(1, 2),
        }
        assert!(volume_bars(&rows, &VolumeBarConfig::new(1.)).is_err());
        assert!(time_bars(&rows, &config()).is_err());
    }
    let mut cfg = config();
    cfg.interval_seconds = 0.;
    assert!(time_bars(&valid, &cfg).is_err());
    assert!(volume_bars(&valid, &VolumeBarConfig::new(f64::NAN)).is_err());
    assert!(time_bars(&[trade("x", "08:59:59.999", 1.)], &config()).is_err());
    cfg = config();
    cfg.session_starts.remove("S");
    assert!(time_bars(&valid, &cfg).is_err());
    assert!(
        serde_json::from_value::<TimeBarConfig>(
            json!({"intervalSeconds":60,"sessionStarts":{},"emptyBarPolicy":"fill"})
        )
        .is_err()
    );
}
#[test]
fn scaled_ohlc_preserves_missing_fields_and_tick_slack() {
    let rows:Vec<Fields>=serde_json::from_value(json!([
        {"timestamp":"2026-07-01T11:00:00+02:00","open":10001,"high":10000,"low":9900,"close":10000,"volume":null,"symbol":"ABC"},
        {"timestamp":"2026-07-01T11:00:00","open":3,"high":1,"low":5,"close":4,"volume":-1},
        {"open":"x","high":null,"volume":false}
    ])).unwrap();
    let cfg = ValidationConfig {
        price_scale: 0.01,
        tolerance_ticks: 1.,
        tick_size: 0.01,
    };
    let v = validate_bars(&rows, &cfg).unwrap();
    assert!(v[0].valid);
    assert_eq!(v[0].provenance["symbol"], "ABC");
    assert_eq!(v[0].raw_bar, rows[0]);
    assert_eq!(v[0].normalized_prices.unwrap().high, 100.);
    assert_eq!(
        v[1].issues,
        [
            "INVALID_TIMESTAMP",
            "HIGH_BELOW_LOW",
            "HIGH_BELOW_BODY",
            "LOW_ABOVE_BODY",
            "NEGATIVE_VOLUME"
        ]
    );
    assert_eq!(
        v[2].issues,
        [
            "MISSING_TIMESTAMP",
            "INVALID_OPEN",
            "INVALID_HIGH",
            "INVALID_LOW",
            "INVALID_CLOSE",
            "INVALID_VOLUME"
        ]
    );
    assert_eq!(v[2].normalized_prices, None);
    assert!(
        validate_bars(
            &[],
            &ValidationConfig {
                tick_size: -1.,
                ..cfg
            }
        )
        .is_err()
    );
}
