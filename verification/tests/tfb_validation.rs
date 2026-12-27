//! Complete reference comparisons for tfb-validation.
use serde_json::Value;
use tfb_validation as lib;
mod support;

#[test]
fn expanding_backtest() {
    support::check(
        include_str!("../vectors/D40-F01-A01.jsonl"),
        39,
        |args: &Value| {
            let x = serde_json::from_value(args[0].clone()).map_err(|e| e.to_string())?;
            lib::expanding_backtest(&x).map_err(|e| e.to_string())
        },
    );
}
#[test]
fn rolling_backtest() {
    support::check(
        include_str!("../vectors/D40-F01-A02.jsonl"),
        36,
        |args: &Value| {
            let x = serde_json::from_value(args[0].clone()).map_err(|e| e.to_string())?;
            lib::rolling_backtest(&x).map_err(|e| e.to_string())
        },
    );
}
#[test]
fn walk_forward() {
    support::check(
        include_str!("../vectors/D40-F01-A03.jsonl"),
        41,
        |args: &Value| {
            let x = serde_json::from_value(args[0].clone()).map_err(|e| e.to_string())?;
            lib::walk_forward(&x).map_err(|e| e.to_string())
        },
    );
}
#[test]
fn purged_folds() {
    support::check(
        include_str!("../vectors/D40-F01-A04.jsonl"),
        37,
        |args: &Value| {
            let x = serde_json::from_value(args[0].clone()).map_err(|e| e.to_string())?;
            lib::purged_folds(&x).map_err(|e| e.to_string())
        },
    );
}
#[test]
fn audit_embargo() {
    support::check(
        include_str!("../vectors/D40-F01-A06.jsonl"),
        43,
        |args: &Value| {
            let x = serde_json::from_value(args[0].clone()).map_err(|e| e.to_string())?;
            lib::audit_embargo(&x).map_err(|e| e.to_string())
        },
    );
}
#[test]
fn audit_look_ahead() {
    support::check(
        include_str!("../vectors/D40-F02-A01.jsonl"),
        41,
        |args: &Value| {
            let x = serde_json::from_value(args[0].clone()).map_err(|e| e.to_string())?;
            lib::audit_look_ahead(&x).map_err(|e| e.to_string())
        },
    );
}
