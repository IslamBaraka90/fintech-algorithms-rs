use tfb_actions::*;

fn main() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let result = backward_split_adjustment(&SplitInput {
        prices: vec![120., 124., 62.],
        volumes: vec![10., 20., 40.],
        event_index: 2,
        post_split_shares_per_pre_split_share: 2.,
    })?;
    println!("{result:#?}");
    Ok(())
}
