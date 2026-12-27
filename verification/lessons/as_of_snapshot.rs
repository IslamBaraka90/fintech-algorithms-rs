use tfb_market_data::*;

fn main() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let observations: Vec<_> = [(2, 105.), (5, 96.)]
        .into_iter()
        .map(|(day, value)| BitemporalRecord {
            entity: "DEMO".into(),
            feature: "close".into(),
            observation_time: "2026-01-02T21:00:00Z".into(),
            available_at: format!("2026-01-0{day}T21:00:00Z"),
            revision: u64::from(day == 5),
            value,
            record_id: format!("day-{day}"),
            extra: Default::default(),
        })
        .collect();
    let result = as_of_snapshot(&observations, "2026-01-03T21:00:00Z", None)?;
    assert_eq!(result[0].value, 105.);
    println!("{result:#?}");
    Ok(())
}
