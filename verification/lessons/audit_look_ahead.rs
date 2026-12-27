use tfb_validation::*;

fn main() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let result = audit_look_ahead(&LookAheadInput {
        decision: 9,
        delay: 1,
        facts: vec![Fact {
            id: "report".into(),
            observed: 7,
            public_at: 8,
            received: Some(10),
        }],
        entries: vec![
            Entry {
                id: "first".into(),
                cutoff: 11,
                at: 12,
                price: 100,
            },
            Entry {
                id: "second".into(),
                cutoff: 14,
                at: 15,
                price: 110,
            },
        ],
        exit: Exit { at: 19, price: 121 },
    })?;
    println!("{result:#?}");
    Ok(())
}
