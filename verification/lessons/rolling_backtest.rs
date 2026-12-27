use tfb_validation::*;

fn main() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let result = rolling_backtest(&RollingInput {
        returns_bps: vec![-2, 4, -6, 8, 10],
        short: 2,
        long: 4,
    })?;
    println!("{result:#?}");
    Ok(())
}
