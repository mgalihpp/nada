//! Domain rules shared by every backend crate: errors, ownership policy, normalisation,
//! cursors, and the repository traits services are written against.
#![forbid(unsafe_code)]

pub mod cursor;
pub mod error;
pub mod media;
pub mod normalize;
pub mod policy;
pub mod admin;
pub mod catalog;
pub mod events;
pub mod home;
pub mod library;
pub mod player;
pub mod playlists;
pub mod recommend;
pub mod search;
pub mod tracks;
pub mod uploads;
pub mod users;

pub use error::{AppError, AppResult};
