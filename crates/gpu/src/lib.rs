mod constants;
pub mod model;
mod services;

pub use model::{Error, ExecutionReport};
pub use services::execute_compute;
