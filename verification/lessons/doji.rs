use tfb_ta::*;

fn main() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let context = Context {
        prior_bodies: vec![2.; 5],
        prior_ranges: vec![5.; 5],
        trend_context: Trend::Sideways,
        tick_size: 0.1,
    };
    let result = doji(&SingleCandle {
        current: Ohlc {
            open: 100.0,
            high: 103.0,
            low: 98.0,
            close: 100.5,
        },
        context,
    })?;
    assert!(result.matched);
    println!("{result:#?}");
    Ok(())
}
