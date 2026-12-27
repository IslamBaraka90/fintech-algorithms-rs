#![doc = include_str!("../README.md")]

mod averages;
mod momentum;
mod volatility;

pub use averages::*;
pub use momentum::*;
pub use tfb_types::{Error, Hlc, Result};
pub use volatility::*;

fn period(n: usize) -> Result<usize> {
    if n == 0 {
        return Err(Error::new("period", "must be positive"));
    }
    Ok(n)
}
fn nonempty(values: &[f64]) -> Result<()> {
    if values.is_empty() {
        return Err(Error::new("values", "must be nonempty"));
    }
    Ok(())
}

fn series<T>(values: &[f64], mut update: impl FnMut(f64) -> Result<T>) -> Result<Vec<T>> {
    values
        .iter()
        .enumerate()
        .map(|(i, &x)| update(x).map_err(|e| e.at(i)))
        .collect()
}
