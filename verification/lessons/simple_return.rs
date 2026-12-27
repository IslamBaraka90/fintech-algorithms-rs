use tfb_performance::*;

fn main() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let result = simple_return(&ReturnInput::new(100., 110.))?;
    println!("{result:#?}");
    Ok(())
}
