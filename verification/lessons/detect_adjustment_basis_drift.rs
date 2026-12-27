use tfb_market_data::*;

fn main() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let input = serde_json::from_str(
        r#"{
  "provider": "synthetic-provider",
  "dataset": "daily-equity-bars",
  "instrument_id": "SYNTH-ABC",
  "price_field": "close",
  "basis_id": "split-adjusted-v1",
  "baseline_observed_at": "2026-06-12T20:00:00Z",
  "candidate_observed_at": "2026-06-16T20:00:00Z",
  "tolerance_bps": 1,
  "baseline_rows": [
    {
      "date": "2026-06-11",
      "raw_price": 102,
      "adjusted_price": 102
    },
    {
      "date": "2026-06-12",
      "raw_price": 104,
      "adjusted_price": 104
    }
  ],
  "candidate_rows": [
    {
      "date": "2026-06-10",
      "raw_price": 100,
      "adjusted_price": 50
    },
    {
      "date": "2026-06-11",
      "raw_price": 102,
      "adjusted_price": 51
    }
  ],
  "actions": []
}"#,
    )?;
    let result = detect_adjustment_basis_drift(&input)?;
    println!("{result:#?}");
    Ok(())
}
