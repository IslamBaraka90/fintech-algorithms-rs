use tfb_ta::*;

fn main() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let context = Context {
        prior_bodies: vec![2.; 5],
        prior_ranges: vec![5.; 5],
        trend_context: Trend::Downtrend,
        tick_size: 0.1,
    };
    let result = bullish_engulfing(&CandlePair {
        first: Ohlc {
            open: 105.0,
            high: 105.5,
            low: 101.5,
            close: 102.0,
        },
        second: Ohlc {
            open: 101.5,
            high: 106.0,
            low: 101.0,
            close: 105.5,
        },
        context,
        price_tolerance_ticks: 2.,
    })?;
    assert!(result.pattern.matched);
    println!("{result:#?}");
    Ok(())
}
