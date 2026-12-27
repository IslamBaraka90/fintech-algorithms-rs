//! Validation at the shared type boundary.
use serde_json::json;
use tfb_types::*;
#[test]
fn inclusive_prices_and_inverted_bounds() {
    for row in [(1., 1., 1.), (2., 1., 1.), (2., 1., 2.), (-1., -3., -2.)] {
        Hlc::new(row.0, row.1, row.2).unwrap();
    }
    assert!(Hlc::new(1., 2., 1.).is_err());
    assert!(Hlc::new(3., 1., 4.).is_err());
    for x in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert!(Hlc::new(x, 1., 2.).is_err());
        assert!(Hlc::new(3., x, 2.).is_err());
        assert!(Hlc::new(3., 1., x).is_err());
    }
}
#[test]
fn trade_wire_contract_and_validation() {
    let input = json!({"tradeId":"T","symbol":"X","session":"day","price":1.0,"volume":2.0,"currency":"USD","timestamp":"2026-01-01T00:00:00Z"});
    let mut trade: Trade = serde_json::from_value(input.clone()).unwrap();
    trade.validate().unwrap();
    assert_eq!(serde_json::to_value(&trade).unwrap(), input);
    trade.price = 0.;
    let err = trade.validate().unwrap_err().at(7);
    assert_eq!(err.index, Some(7));
    assert_eq!(err.to_string(), "row 7, price: must be positive");
    trade.price = 1.;
    trade.volume = f64::NAN;
    assert_eq!(trade.validate().unwrap_err().field, "volume");
    trade.volume = 1.;
    trade.symbol.clear();
    assert_eq!(trade.validate().unwrap_err().field, "symbol");
}
#[test]
fn shared_price_conversion_and_names() {
    let p = Ohlc {
        open: 11.,
        high: 13.,
        low: 9.,
        close: 10.,
    };
    assert_eq!(Hlc::from(p), Hlc::new(13., 9., 10.).unwrap());
    assert_eq!(json!(CloseReason::StreamEnd), "stream_end");
    assert_eq!(json!(CloseReason::SessionEnd), "session_end");
    assert!(positive("price", -0.).is_err());
    assert!(finite("value", -1.).is_ok());
}

#[test]
fn series_identity_quote_bounds_and_visibility() {
    let key = SeriesKey {
        instrument_id: InstrumentId::new("V:XYZ").unwrap(),
        currency: "USD".into(),
        unit: "dollars per share".into(),
        basis_id: "raw".into(),
    };
    let changed = SeriesKey {
        basis_id: "split".into(),
        ..key.clone()
    };
    assert_eq!(
        key.check_compatible(&changed).unwrap_err().field,
        "basis_id"
    );
    key.check_compatible(&key).unwrap();
    assert!(serde_json::from_str::<InstrumentId>(r#"" ""#).is_err());
    assert_eq!(key.instrument_id.as_str(), "V:XYZ");
    assert!(serde_json::from_str::<Quote>("[0,1]").is_err());
    assert_eq!(json!(Quote::new(2., 1.).unwrap()), json!([2.0, 1.0]));
    let t = ObservationTimes {
        observation_ms: 2,
        available_ms: 5,
    };
    assert!(t.visible_at(5, 2));
    assert!(!t.visible_at(4, 2));
    assert!(!t.visible_at(5, 1));
}
