//! License and archive helpers shared by release builders.
use std::{collections::BTreeMap, error::Error};
pub type Result<T> = std::result::Result<T, Box<dyn Error + Send + Sync>>;
pub type Files = BTreeMap<String, Vec<u8>>;
mod licenses;
pub use licenses::notices;
