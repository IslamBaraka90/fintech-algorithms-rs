use tfb_validation::*;

fn main() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let events = [(0, 4), (1, 3), (3, 6), (4, 5), (5, 9), (7, 8)]
        .into_iter()
        .map(|(start, end)| Span { start, end })
        .collect();
    let result = purged_folds(&PurgeInput { events, folds: 3 })?;
    println!("{result:#?}");
    Ok(())
}
