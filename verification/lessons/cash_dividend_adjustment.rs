use tfb_actions::*;

fn main() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let input = serde_json::from_str(
        r#"{
  "asOf": "2026-01-09T23:00:00Z",
  "returnVariant": "gross",
  "priceCurrency": "USD",
  "anchorBasis": "latest_raw_close",
  "specialDistributionPolicy": "exclude",
  "observations": [
    {
      "date": "2026-01-02",
      "close": 100,
      "availableAt": "2026-01-02T21:01:00Z"
    },
    {
      "date": "2026-01-05",
      "close": 102,
      "availableAt": "2026-01-05T21:01:00Z"
    },
    {
      "date": "2026-01-06",
      "close": 99,
      "availableAt": "2026-01-06T21:01:00Z"
    },
    {
      "date": "2026-01-07",
      "close": 101,
      "availableAt": "2026-01-07T21:01:00Z"
    },
    {
      "date": "2026-01-08",
      "close": 98,
      "availableAt": "2026-01-08T21:01:00Z"
    },
    {
      "date": "2026-01-09",
      "close": 100,
      "availableAt": "2026-01-09T21:01:00Z"
    }
  ],
  "eventRevisions": [
    {
      "eventId": "SYNTH-DIV-A",
      "revision": 1,
      "status": "confirmed",
      "classification": "ordinary",
      "exDate": "2026-01-06",
      "grossDividend": 2.5,
      "dividendCurrency": "USD",
      "withholdingRate": 0.15,
      "fxRateToPriceCurrency": 1,
      "fxObservedAt": null,
      "availableAt": "2026-01-05T15:00:00Z",
      "sourceId": "SYNTHETIC-ACTION-FEED"
    }
  ]
}"#,
    )?;
    let result = cash_dividend_adjustment(&input)?;
    println!("{result:#?}");
    Ok(())
}
