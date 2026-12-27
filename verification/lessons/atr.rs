use tfb_indicators::*;

fn main() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let close = [100., 105., 101., 102., 99., 106., 110., 103.];
    let high = close.map(|v| v + 2.);
    let low = close.map(|v| v - 1.);

    let result = atr(&high, &low, &close, 3)?;
    println!("{result:#?}");
    Ok(())
}
