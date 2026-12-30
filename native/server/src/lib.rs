//! Production static file service, also used for local preview.
pub mod cli;
pub mod site;

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;
