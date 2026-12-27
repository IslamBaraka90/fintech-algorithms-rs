//! Complete reference comparisons for tfb-ta.
use serde_json::Value;
use tfb_ta as lib;
mod support;

#[test]
fn doji() {
    support::check(
        include_str!("../vectors/D06-F02-A01.jsonl"),
        428,
        |args: &Value| {
            lib::doji(&serde_json::from_value(args[0].clone()).unwrap()).map_err(|e| e.to_string())
        },
    );
}
#[test]
fn hammer() {
    support::check(
        include_str!("../vectors/D06-F02-A06.jsonl"),
        428,
        |args: &Value| {
            lib::hammer(&serde_json::from_value(args[0].clone()).unwrap())
                .map_err(|e| e.to_string())
        },
    );
}
#[test]
fn bullish_engulfing() {
    support::check(
        include_str!("../vectors/D06-F03-A01.jsonl"),
        428,
        |args: &Value| {
            lib::bullish_engulfing(&serde_json::from_value(args[0].clone()).unwrap())
                .map_err(|e| e.to_string())
        },
    );
}
#[test]
fn bearish_engulfing() {
    support::check(
        include_str!("../vectors/D06-F03-A02.jsonl"),
        428,
        |args: &Value| {
            lib::bearish_engulfing(&serde_json::from_value(args[0].clone()).unwrap())
                .map_err(|e| e.to_string())
        },
    );
}
#[test]
fn detect_causal_pivots() {
    support::check(
        include_str!("../vectors/D08-F01-A01.jsonl"),
        9,
        |args: &Value| {
            let bars: Vec<lib::PivotBar> = serde_json::from_value(args[0].clone()).unwrap();
            lib::detect_causal_pivots(
                &bars,
                args[1].as_u64().unwrap() as usize,
                args[2].as_u64().unwrap() as usize,
                args[3].as_f64().unwrap(),
            )
            .map_err(|e| e.to_string())
        },
    );
}
#[test]
fn rolling_support_and_resistance() {
    support::check(
        include_str!("../vectors/D08-F01-A10.jsonl"),
        10,
        |args: &Value| {
            lib::rolling_support_and_resistance(&serde_json::from_value(args[0].clone()).unwrap())
                .map_err(|e| e.to_string())
        },
    );
}
