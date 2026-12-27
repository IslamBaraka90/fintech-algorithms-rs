use tfb_performance::*;

fn main() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let result = holding_period_return(&ReturnInput::holding(100., vec![0.1, -0.05, 0.08]))?;
    println!("{result:#?}");
    Ok(())
}
