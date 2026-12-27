//! Complete reference comparisons for tfb-actions.
use serde_json::Value;
use tfb_actions as lib;
mod support;

#[test]
fn backward_split_adjustment() {
    support::check(
        include_str!("../vectors/D02-F01-A01.jsonl"),
        13,
        |args: &Value| {
            let x = serde_json::from_value(args[0].clone()).map_err(|e| e.to_string())?;
            lib::backward_split_adjustment(&x).map_err(|e| e.to_string())
        },
    );
}
#[test]
fn cash_dividend_adjustment() {
    support::check(
        include_str!("../vectors/D02-F01-A03.jsonl"),
        20,
        |args: &Value| {
            let x = serde_json::from_value(args[0].clone()).map_err(|e| e.to_string())?;
            lib::cash_dividend_adjustment(&x).map_err(|e| e.to_string())
        },
    );
}
#[test]
fn historical_constituents() {
    support::check(
        include_str!("../vectors/D02-F04-A01.jsonl"),
        6,
        |args: &Value| {
            let x = serde_json::from_value(args[0].clone()).map_err(|e| e.to_string())?;
            lib::historical_constituents(&x).map_err(|e| e.to_string())
        },
    );
}
#[test]
fn reconcile_corporate_action() {
    support::check(
        include_str!("../vectors/D02-F04-A05.jsonl"),
        92,
        |args: &Value| {
            let x = serde_json::from_value(args[0].clone()).map_err(|e| e.to_string())?;
            lib::reconcile_corporate_action(&x).map_err(|e| e.to_string())
        },
    );
}
