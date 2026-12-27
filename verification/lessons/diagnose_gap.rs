use tfb_market_data::*;

fn main() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let input = serde_json::from_str(
        r#"{
  "case_id": "C01",
  "scenario": "canonical",
  "timestamp": "2026-07-13T13:30:00Z",
  "bar_state": "present",
  "session_status": "open",
  "halt_status": "inactive",
  "heartbeat_status": "healthy",
  "sequence_status": "continuous",
  "activity_status": "trades",
  "activity_independent": true,
  "evidence_ids": [
    "BAR-001",
    "CAL-2026C"
  ]
}"#,
    )?;
    let result = diagnose_gap(&input)?;
    println!("{result:#?}");
    Ok(())
}
