//! Storage keys and the signer interface. Keys are always built by the server, never from a
//! user's filename, so a path can never escape `MEDIA_DIR`.

use api_types::{Cover, TrackId, UserId};
use uuid::Uuid;

pub fn original_key(user: UserId, track: TrackId) -> String {
    format!("originals/{user}/{track}")
}

pub fn audio_key(track: TrackId, kbps: u32) -> String {
    format!("audio/{track}/{kbps}.m4a")
}

/// Cover keys share a prefix; the three sizes live under it as `64.jpg`, `300.jpg`, `640.jpg`.
pub fn cover_prefix(kind: &str, id: Uuid, version: Uuid) -> String {
    format!("covers/{kind}/{id}/{version}")
}

pub const COVER_SIZES: [u32; 3] = [64, 300, 640];

pub fn cover_size_key(prefix: &str, size: u32) -> String {
    format!("{prefix}/{size}.jpg")
}

/// Turns a storage key into a URL the browser can load. Implemented by the storage crate.
pub trait UrlSigner: Send + Sync {
    /// Short-lived URL for audio (10 minutes).
    fn audio_url(&self, key: &str) -> (String, time::OffsetDateTime);
    /// Day-stable URL for images, so the browser cache keeps working.
    fn image_url(&self, key: &str) -> String;

    fn cover(&self, prefix: Option<&str>, color: Option<&str>) -> Option<Cover> {
        let prefix = prefix?;
        Some(Cover {
            small: self.image_url(&cover_size_key(prefix, 64)),
            medium: self.image_url(&cover_size_key(prefix, 300)),
            large: self.image_url(&cover_size_key(prefix, 640)),
            color: color.map(str::to_owned),
        })
    }

    fn avatar(&self, prefix: Option<&str>) -> Option<String> {
        prefix.map(|p| self.image_url(&cover_size_key(p, 300)))
    }
}
