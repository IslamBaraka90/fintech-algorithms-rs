use tfb_market_data::*;

fn main() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let rows: Vec<_> = serde_json::from_str(
        r#"[
  {
    "source_id": "SIP-X",
    "session_id": "2026-07-20",
    "instrument_id": "XYZ",
    "event_id": "E2",
    "trade_id": "T1",
    "action": "CORRECT",
    "ref_event_id": "E1",
    "receive_ts": "2026-07-20T13:30:00.003Z",
    "sequence": 2,
    "price": 101,
    "size": 12
  },
  {
    "source_id": "SIP-X",
    "session_id": "2026-07-20",
    "instrument_id": "XYZ",
    "event_id": "E1",
    "trade_id": "T1",
    "action": "NEW",
    "receive_ts": "2026-07-20T13:30:00.004Z",
    "sequence": 1,
    "price": 100,
    "size": 10
  },
  {
    "source_id": "SIP-X",
    "session_id": "2026-07-20",
    "instrument_id": "XYZ",
    "event_id": "E1",
    "trade_id": "T1",
    "action": "NEW",
    "receive_ts": "2026-07-20T13:30:00.004Z",
    "sequence": 1,
    "price": 100,
    "size": 10
  }
]"#,
    )?;
    let result = resolve_trades(&rows);
    println!("{result:#?}");
    Ok(())
}
