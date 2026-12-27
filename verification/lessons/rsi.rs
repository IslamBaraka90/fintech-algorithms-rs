use tfb_indicators::*;

fn main() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let close = [100., 105., 101., 102., 99., 106., 110., 103.];

    let result = rsi(&close, 3)?;
    println!("{result:#?}");
    Ok(())
}
