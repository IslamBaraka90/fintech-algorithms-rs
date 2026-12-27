use tfb_validation::*;

fn main() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let events = [
        (2, 4, 0),
        (7, 11, 2),
        (10, 14, 2),
        (14, 15, 2),
        (16, 17, 0),
        (17, 18, 4),
        (18, 19, 4),
    ]
    .into_iter()
    .map(|(start, end, history)| Event {
        start,
        end,
        history,
    })
    .collect();
    let result = audit_embargo(&EmbargoInput {
        events,
        test: vec![2],
        duration: 3,
    })?;
    println!("{result:#?}");
    Ok(())
}
