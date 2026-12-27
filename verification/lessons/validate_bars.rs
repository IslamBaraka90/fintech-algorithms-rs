use tfb_market_data::*;

fn main() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let rows: Vec<_> = serde_json::from_str(
        r#"[
  {
    "bar_id": "B01",
    "source": "SYNTHETIC",
    "symbol": "DEMO",
    "timestamp": "2026-07-20T09:30:00Z",
    "open": 100,
    "high": 102,
    "low": 99,
    "close": 101,
    "volume": 1000
  },
  {
    "bar_id": "B02",
    "source": "SYNTHETIC",
    "symbol": "DEMO",
    "timestamp": "2026-07-20T09:31:00Z",
    "open": 100,
    "high": 98,
    "low": 99,
    "close": 101,
    "volume": 1000
  }
]"#,
    )?;
    let config = serde_json::from_str(
        r#"{
  "tickSize": 0.01,
  "toleranceTicks": 1,
  "priceScale": 1
}"#,
    )?;
    let result = validate_bars(&rows, &config)?;
    println!("{result:#?}");
    Ok(())
}
