use tfb_market_data::*;

fn main() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let rows: Vec<_> = serde_json::from_str(
        r#"[
  {
    "event_id": "E01",
    "kind": "quote",
    "source_event_ts": "2026-07-22T09:30:00.000Z",
    "observed_ts": "2026-07-22T09:30:00.100Z",
    "bid": 100,
    "ask": 100.02,
    "clock_sync_ok": true,
    "session_id": "S1",
    "session_state": "ACTIVE",
    "activity_expected": true
  },
  {
    "event_id": "E02",
    "kind": "heartbeat",
    "observed_ts": "2026-07-22T09:30:00.900Z",
    "session_id": "S1",
    "session_state": "ACTIVE",
    "activity_expected": true
  },
  {
    "event_id": "E03",
    "kind": "check",
    "observed_ts": "2026-07-22T09:30:01.200Z",
    "session_id": "S1",
    "session_state": "ACTIVE",
    "activity_expected": true
  }
]"#,
    )?;
    let config = serde_json::from_str(
        r#"{
  "max_source_event_age_ms": 1200,
  "max_transport_age_ms": 250,
  "unchanged_threshold_ms": 3000,
  "heartbeat_timeout_ms": 1200
}"#,
    )?;
    let result = detect_stale_quotes(&rows, config)?;
    println!("{result:#?}");
    Ok(())
}
