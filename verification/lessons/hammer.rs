use tfb_ta::*;

fn main() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let context = Context {
        prior_bodies: vec![2.; 5],
        prior_ranges: vec![5.; 5],
        trend_context: Trend::Downtrend,
        tick_size: 0.1,
    };
    let result = hammer(&SingleCandle {
        current: Ohlc {
            open: 102.0,
            high: 103.2,
            low: 100.0,
            close: 103.0,
        },
        context,
    })?;
    assert!(result.matched);
    println!("{result:#?}");
    Ok(())
}
