//! Complete reference comparisons for tfb-performance.
use serde_json::Value;
use tfb_performance as lib;
mod support;

#[test]
fn simple_return() {
    support::check(
        include_str!("../vectors/D00-F02-A06.jsonl"),
        21,
        |args: &Value| {
            let x = serde_json::from_value(args[0].clone()).map_err(|e| e.to_string())?;
            lib::simple_return(&x).map_err(|e| e.to_string())
        },
    );
}
#[test]
fn holding_period_return() {
    support::check(
        include_str!("../vectors/D00-F02-A08.jsonl"),
        15,
        |args: &Value| {
            let x = serde_json::from_value(args[0].clone()).map_err(|e| e.to_string())?;
            lib::holding_period_return(&x).map_err(|e| e.to_string())
        },
    );
}
#[test]
fn volatility() {
    support::check(
        include_str!("../vectors/D00-F11-A01.jsonl"),
        20,
        |args: &Value| {
            let x = serde_json::from_value(args[0].clone()).map_err(|e| e.to_string())?;
            lib::volatility(&x).map_err(|e| e.to_string())
        },
    );
}
#[test]
fn drawdown() {
    support::check(
        include_str!("../vectors/D00-F11-A03.jsonl"),
        20,
        |args: &Value| {
            let x = serde_json::from_value(args[0].clone()).map_err(|e| e.to_string())?;
            lib::drawdown(&x).map_err(|e| e.to_string())
        },
    );
}
