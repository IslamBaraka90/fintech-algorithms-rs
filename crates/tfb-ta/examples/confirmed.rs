//! Run with cargo run -p tfb-ta --example confirmed.
use tfb_indicators::Sma;
use tfb_ta::{Hlc, PivotBar, PivotDetector, Result};
fn main() -> Result<()> {
    let mut pivots = PivotDetector::new(2, 2, 0.)?;
    let mut average = Sma::new(3)?;
    for (index, high) in [10., 12., 15., 13., 11.].into_iter().enumerate() {
        let bar = PivotBar {
            timestamp: format!("2026-01-01T{index:02}:00:00Z"),
            prices: Hlc::new(high, high - 2., high - 1.)?,
        };
        let current = average.update(bar.prices.close)?;
        for pivot in pivots.update(&bar)? {
            println!(
                "{} confirmed {:?} at index {} (price {}, current SMA {:?})",
                bar.timestamp, pivot.kind, pivot.event_index, pivot.price, current
            );
        }
    }
    Ok(())
}
