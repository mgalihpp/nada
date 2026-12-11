//! Domain rules shared by every backend crate: errors, ownership policy, normalisation,
//! cursors, and the repository traits services are written against.
#![forbid(unsafe_code)]

pub mod cursor;
pub mod error;
pub mod media;
pub mod normalize;
pub mod policy;

pub use error::{AppError, AppResult};
