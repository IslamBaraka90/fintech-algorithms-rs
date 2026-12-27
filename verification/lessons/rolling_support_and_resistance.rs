use tfb_ta::*;

fn main() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let bars = [10., 12., 30.]
        .into_iter()
        .enumerate()
        .map(|(i, p)| LevelBar {
            timestamp: format!("day-{i}"),
            prices: Ohlc {
                open: p,
                high: p + 1.,
                low: p - 1.,
                close: p,
            },
            basis: "raw".into(),
            volume: 100.,
            benchmark: None,
        })
        .collect();
    let parameters = LevelParameters {
        period: Some(2),
        ..Default::default()
    };
    let result = rolling_support_and_resistance(&LevelInput { bars, parameters })?;
    println!("{result:#?}");
    Ok(())
}
