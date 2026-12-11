//! Wire contract shared by the server and the Dioxus web app. Depends on serde only, so it
//! compiles to WebAssembly unchanged.
#![forbid(unsafe_code)]

mod discovery;
pub mod dto;
pub mod enums;
pub mod error;
pub mod ids;
pub mod lrc;
pub mod validate;

pub use discovery::*;
pub use dto::*;
pub use enums::*;
pub use error::{ErrorBody, ErrorDetail, FieldError};
pub use ids::*;

/// Prefix of every JSON endpoint.
pub const API_PREFIX: &str = "/api/v1";
/// Header the refresh and logout endpoints require, as a CSRF guard.
pub const CSRF_HEADER: &str = "x-requested-with";
pub const CSRF_VALUE: &str = "nada";
