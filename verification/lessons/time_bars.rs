use tfb_market_data::*;

fn main() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let trades: Vec<_> = [(100., 75.), (102., 35.)]
        .into_iter()
        .enumerate()
        .map(|(i, (price, volume))| Trade {
            trade_id: format!("T{i}"),
            timestamp: format!("2026-01-05T14:30:0{i}.000Z"),
            session: "S1".into(),
            symbol: "SYNTH".into(),
            price,
            volume,
            currency: "USD".into(),
            sequence: None,
        })
        .collect();
    let config = serde_json::from_str(
        r#"{
  "intervalSeconds": 60,
  "sessionStarts": {
    "S1": "2026-01-05T14:30:00.000Z"
  },
  "emptyBarPolicy": "omit",
  "closePartial": true
}"#,
    )?;
    let result = time_bars(&trades, &config)?;
    println!("{result:#?}");
    Ok(())
}
