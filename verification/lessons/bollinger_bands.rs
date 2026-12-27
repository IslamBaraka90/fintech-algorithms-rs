use tfb_indicators::*;

fn main() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let close = [100., 105., 101., 102., 99., 106., 110., 103.];

    let result = bollinger_bands(&close, 3, 2.)?;
    println!("{result:#?}");
    Ok(())
}
