#![doc = include_str!("../README.md")]
mod forecast;
mod purge;
mod timing;
mod walk;
pub use forecast::*;
pub use purge::*;
pub use timing::*;
pub use walk::*;
const LIMIT: u32 = 1_000_000_000;
