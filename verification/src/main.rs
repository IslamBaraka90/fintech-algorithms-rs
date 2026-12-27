//! Offline replay across all three crates.
use tfb_indicators::sma;
use tfb_market_data::{BitemporalRecord, as_of_snapshot, leakage_audit};
use tfb_types::{Error, Result};

fn close(day: u8) -> String {
    format!("2026-01-{day:02}T21:00:00Z")
}
fn history() -> Vec<BitemporalRecord> {
    [(1, 1, 100.), (2, 2, 105.), (3, 3, 101.), (2, 5, 96.)]
        .into_iter()
        .map(|(day, arrival, value)| BitemporalRecord {
            entity: "SYNTH".into(),
            feature: "close".into(),
            observation_time: close(day),
            available_at: close(arrival),
            revision: u64::from(arrival != day),
            value,
            record_id: format!("day-{day}-received-{arrival}"),
            extra: Default::default(),
        })
        .collect()
}
#[derive(Debug, PartialEq)]
struct Replay {
    closes: Vec<f64>,
    average: f64,
    next_open_order: Option<f64>,
}
fn replay(rows: &[BitemporalRecord], knowledge_day: u8) -> Result<Replay> {
    // Hold knowledge time fixed as we reconstruct the three observation dates.
    let mut closes = Vec::new();
    for day in 1..=3 {
        let snapshot = as_of_snapshot(rows, &close(knowledge_day), Some(&close(day)))?;
        let row = snapshot
            .first()
            .filter(|r| r.observation_time == close(day))
            .ok_or(Error::new(
                "close",
                "missing observation in synthetic replay",
            ))?;
        closes.push(row.value);
    }
    let average = sma(&closes, 3)?[2].ok_or(Error::new("sma", "window incomplete"))?;
    let next_open_order = (closes[2] > average).then_some(102.);
    Ok(Replay {
        closes,
        average,
        next_open_order,
    })
}
fn main() -> Result<()> {
    let rows = history();
    let blocked = leakage_audit(&rows, &close(3), None)?;
    println!("Revisions unavailable at day 3 close: {}", blocked.len());
    for (label, day) in [("As known on day 3", 3), ("With day 5 hindsight", 5)] {
        let r = replay(&rows, day)?;
        let decision = match r.next_open_order {
            Some(p) => format!("hypothetical order at {p:.0}"),
            None => "no order".into(),
        };
        println!("{label}: {:?}, SMA {:.0}, {decision}", r.closes, r.average);
    }
    Ok(())
}
#[test]
fn a_late_correction_invents_an_order() {
    let rows = history();
    let actual = replay(&rows, 3).unwrap();
    assert_eq!(actual.average, 102.);
    assert_eq!(actual.next_open_order, None);
    let hindsight = replay(&rows, 5).unwrap();
    assert_eq!(hindsight.average, 99.);
    assert_eq!(hindsight.next_open_order, Some(102.));
    let blocked = leakage_audit(&rows, &close(3), None).unwrap();
    assert_eq!(blocked.len(), 1);
    assert_eq!(blocked[0].record.value, 96.);
}
