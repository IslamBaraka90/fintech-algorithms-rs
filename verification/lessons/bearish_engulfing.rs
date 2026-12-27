use tfb_ta::*;

fn main() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let context = Context {
        prior_bodies: vec![2.; 5],
        prior_ranges: vec![5.; 5],
        trend_context: Trend::Uptrend,
        tick_size: 0.1,
    };
    let result = bearish_engulfing(&CandlePair {
        first: Ohlc {
            open: 102.0,
            high: 105.5,
            low: 101.5,
            close: 105.0,
        },
        second: Ohlc {
            open: 105.5,
            high: 106.0,
            low: 101.0,
            close: 101.5,
        },
        context,
        price_tolerance_ticks: 2.,
    })?;
    assert!(result.pattern.matched);
    println!("{result:#?}");
    Ok(())
}
