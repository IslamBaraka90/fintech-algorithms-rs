use serde::Serialize;
use serde_json::Value;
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

/// Compare full outputs, including rejected cases.
pub fn check<T: Serialize>(lines: &str, count: usize, run: impl Fn(&Value) -> Result<T, String>) {
    assert_eq!(lines.lines().count(), count);
    for line in lines.lines() {
        let case: Value = serde_json::from_str(line).unwrap();
        let label = case["name"].as_str().unwrap();
        let actual = run(&case["args"]);
        if case["error"] == true {
            assert!(actual.is_err(), "{label} should be rejected");
        } else {
            let value = actual.unwrap_or_else(|err| panic!("{label}: {err}"));
            compare(
                label,
                &serde_json::to_value(value).unwrap(),
                &case["expected"],
            );
        }
    }
}
