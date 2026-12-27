//! Compare every output field against independently generated reference cases.
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use tfb_indicators as i;
use tfb_market_data as m;
fn get<T: DeserializeOwned>(args: &Value, index: usize) -> T {
    serde_json::from_value(args[index].clone()).unwrap()
}
fn compare(path: &str, actual: &Value, expected: &Value) {
    match (actual, expected) {
        (Value::Number(a), Value::Number(b)) => {
            let (x, y) = (a.as_f64().unwrap(), b.as_f64().unwrap());
            // Exact counts and integer values. Allow tiny floating point drift.
            let tolerance = if y.fract() == 0. {
                0.
            } else {
                1e-12 * y.abs().max(1.)
            };
            assert!((x - y).abs() <= tolerance, "{path}: got {x}, expected {y}");
        }
        (Value::Array(a), Value::Array(b)) => {
            assert_eq!(a.len(), b.len(), "{path}: length");
            for (idx, (x, y)) in a.iter().zip(b).enumerate() {
                compare(&format!("{path}[{idx}]"), x, y)
            }
        }
        (Value::Object(a), Value::Object(b)) => {
            assert_eq!(
                a.keys().collect::<Vec<_>>(),
                b.keys().collect::<Vec<_>>(),
                "{path}: fields"
            );
            for (key, y) in b {
                compare(&format!("{path}.{key}"), &a[key], y)
            }
        }
        _ => assert_eq!(actual, expected, "{path}"),
    }
}
fn columns<T: serde::Serialize>(rows: Vec<T>) -> Value {
    let mut out = json!({});
    for row in rows {
        for (key, v) in json!(row).as_object().unwrap() {
            if out[key].is_null() {
                out[key] = json!([]);
            }
            out[key].as_array_mut().unwrap().push(v.clone());
        }
    }
    out
}
fn evaluate(id: &str, a: &Value) -> Value {
    let nums = |k| get::<Vec<f64>>(a, k);
    match id {
        "D01-F01-A01" => json!(m::time_bars(&get::<Vec<_>>(a, 0), &get(a, 1)).unwrap()),
        "D01-F01-A03" => json!(m::volume_bars(&get::<Vec<_>>(a, 0), &get(a, 1)).unwrap()),
        "D01-F02-A01" => json!(m::validate_bars(&get::<Vec<_>>(a, 0), &get(a, 1)).unwrap()),
        "D01-F02-A04" => json!(m::detect_stale_quotes(&get::<Vec<_>>(a, 0), get(a, 1)).unwrap()),
        "D01-F02-A05" => json!(m::resolve_trades(&get::<Vec<_>>(a, 0))),
        "D01-F04-A01" => json!(m::diagnose_gap(&get(a, 0)).unwrap()),
        "D01-F04-A05" => {
            let rows: Vec<_> = get(a, 0);
            let knowledge = a[1].as_str().unwrap();
            let valid = a[2].as_str();
            json!({"snapshot":m::as_of_snapshot(&rows,knowledge,valid).unwrap(),
                "audit":m::leakage_audit(&rows,knowledge,valid).unwrap()})
        }
        "D01-F04-A06" => json!(m::detect_adjustment_basis_drift(&get(a, 0)).unwrap()),
        "D07-F01-A01" => json!(i::sma(&nums(0), get(a, 1)).unwrap()),
        "D07-F01-A02" => json!(i::ema(&nums(0), get(a, 1)).unwrap()),
        "D07-F01-A04" => json!(i::rma(&nums(0), get(a, 1)).unwrap()),
        "D07-F02-A01" => json!(i::macd(&nums(0), get(a, 1), get(a, 2), get(a, 3)).unwrap()),
        "D07-F03-A01" => json!({"rsi":i::rsi(&nums(0),get(a,1)).unwrap()}),
        "D07-F04-A01" => columns(i::true_range(&nums(0), &nums(1), &nums(2)).unwrap()),
        "D07-F04-A02" => columns(i::atr(&nums(0), &nums(1), &nums(2), get(a, 3)).unwrap()),
        "D07-F04-A03" => columns(i::bollinger_bands(&nums(0), get(a, 1), get(a, 2)).unwrap()),
        _ => panic!("unknown topic {id}"),
    }
}
macro_rules! vectors {
    ($name:ident,$id:literal,$count:literal) => {
        #[test]
        fn $name() {
            let cases = include_str!(concat!("../vectors/", $id, ".jsonl"));
            assert_eq!(cases.lines().count(), $count);
            for line in cases.lines() {
                let case: Value = serde_json::from_str(line).unwrap();
                let actual = evaluate($id, &case["args"]);
                compare(
                    &format!("{} {}", $id, case["name"]),
                    &actual,
                    &case["expected"],
                );
            }
        }
    };
}
vectors!(time_bars, "D01-F01-A01", 3);
vectors!(volume_bars, "D01-F01-A03", 3);
vectors!(ohlc, "D01-F02-A01", 2);
vectors!(quotes, "D01-F02-A04", 1);
vectors!(lifecycle, "D01-F02-A05", 1);
vectors!(gaps, "D01-F04-A01", 15);
vectors!(snapshot, "D01-F04-A05", 4);
vectors!(drift, "D01-F04-A06", 2);
vectors!(sma, "D07-F01-A01", 4);
vectors!(ema, "D07-F01-A02", 4);
vectors!(rma, "D07-F01-A04", 4);
vectors!(macd, "D07-F02-A01", 4);
vectors!(rsi, "D07-F03-A01", 15);
vectors!(true_range, "D07-F04-A01", 7);
vectors!(atr, "D07-F04-A02", 9);
vectors!(bands, "D07-F04-A03", 9);
