use tfb_validation::*;

fn main() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let result = walk_forward(&WalkInput {
        opens_cents: (100..111).collect(),
        windows: vec![2, 3],
        train: 2,
        block: 2,
        fee_bps: 10,
    })?;
    println!("{result:#?}");
    Ok(())
}
