//! Shared, offline PS4 and PS5 executable loader and census. It contains no backend execution.

pub mod analysis;
pub mod constants;
pub mod formats;
pub mod model;
pub mod services;

pub use model::{CensusReport, Error, Generation};
pub use services::census::census;
