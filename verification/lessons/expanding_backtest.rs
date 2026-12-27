use tfb_validation::*;

fn main() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let result = expanding_backtest(&ExpandingInput {
        levels: vec![Some(100), Some(110), Some(130), Some(140), Some(120)],
        releases: vec![Some(0), Some(3), Some(2), Some(3), Some(4)],
        min_train: 2,
        horizon: 1,
        delay: 0,
    })?;
    println!("{result:#?}");
    Ok(())
}
