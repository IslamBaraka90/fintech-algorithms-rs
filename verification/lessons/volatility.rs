use tfb_performance::*;

fn main() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let input = RiskInput {
        returns: vec![0.01, -0.02, 0.015],
        benchmark: vec![0.008, -0.01, 0.012],
        frequency: 252.,
    };
    let result = volatility(&input)?;
    println!("{result:#?}");
    Ok(())
}
