use tfb_ta::*;

fn main() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let bars: Vec<_> = [10., 12., 15., 13., 11.]
        .into_iter()
        .enumerate()
        .map(|(i, high)| PivotBar {
            timestamp: format!("day-{i}"),
            prices: Hlc {
                high,
                low: high - 2.,
                close: high - 1.,
            },
        })
        .collect();
    let result = detect_causal_pivots(&bars, 2, 2, 0.)?;
    println!("{result:#?}");
    Ok(())
}
