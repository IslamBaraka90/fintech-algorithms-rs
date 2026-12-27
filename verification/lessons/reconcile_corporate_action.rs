use tfb_actions::*;

fn main() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let input = serde_json::from_str(
        r#"{
  "event_reference": "CA-77",
  "security_id": "SYNTH-XYZ",
  "event_type": "stock-split",
  "as_of": "2026-07-05T12:00:00Z",
  "records": [
    {
      "message_id": "P-1",
      "event_reference": "CA-77",
      "security_id": "SYNTH-XYZ",
      "event_type": "stock-split",
      "source": "provider-feed",
      "source_rank": 1,
      "version": 1,
      "available_at": "2026-07-01T09:00:00Z",
      "announcement_date": "2026-07-01",
      "effective_date": "2026-07-15",
      "status": "preliminary",
      "function": "new",
      "supersedes": null
    },
    {
      "message_id": "E-1",
      "event_reference": "CA-77",
      "security_id": "SYNTH-XYZ",
      "event_type": "stock-split",
      "source": "exchange-notice",
      "source_rank": 2,
      "version": 1,
      "available_at": "2026-07-03T11:00:00Z",
      "announcement_date": "2026-07-01",
      "effective_date": "2026-07-16",
      "status": "confirmed",
      "function": "new",
      "supersedes": null
    }
  ]
}"#,
    )?;
    let result = reconcile_corporate_action(&input)?;
    println!("{result:#?}");
    Ok(())
}
