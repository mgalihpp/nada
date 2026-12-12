//! Tracks downloaded for offline play. The audio bytes sit in the `nada-audio` Cache Storage
//! bucket under `/offline/<track_id>`; `public/sw.js` serves that path, Range requests included.

use api_types::TrackId;

pub const CACHE: &str = "nada-audio";

pub fn url(id: TrackId) -> String {
    format!("/offline/{id}")
}

#[cfg(target_arch = "wasm32")]
async fn cache() -> Option<web_sys::Cache> {
    use wasm_bindgen::JsCast;
    use wasm_bindgen_futures::JsFuture;
    let win = web_sys::window()?;
    // Cache Storage only exists in a secure context; over plain HTTP `caches` is undefined.
    if !win.is_secure_context() {
        return None;
    }
    let caches = win.caches().ok()?;
    JsFuture::from(caches.open(CACHE)).await.ok()?.dyn_into().ok()
}

/// Fetches the signed audio URL and stores it. Returns false on any failure.
pub async fn download(id: TrackId, signed_url: &str) -> bool {
    #[cfg(target_arch = "wasm32")]
    {
        use wasm_bindgen::JsCast;
        use wasm_bindgen_futures::JsFuture;
        let Some(window) = web_sys::window() else { return false };
        let Some(cache) = cache().await else { return false };
        let Ok(res) = JsFuture::from(window.fetch_with_str(signed_url)).await else { return false };
        let Ok(res) = res.dyn_into::<web_sys::Response>() else { return false };
        if !res.ok() || res.status() == 206 {
            return false;
        }
        JsFuture::from(cache.put_with_str(&url(id), &res)).await.is_ok()
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = (id, signed_url);
        false
    }
}

/// Every track stored for offline play, read from the cache keys.
pub async fn list() -> Vec<TrackId> {
    #[cfg(target_arch = "wasm32")]
    {
        use wasm_bindgen::JsCast;
        use wasm_bindgen_futures::JsFuture;
        let Some(cache) = cache().await else { return Vec::new() };
        let Ok(keys) = JsFuture::from(cache.keys()).await else { return Vec::new() };
        js_sys::Array::from(&keys)
            .iter()
            .filter_map(|r| r.dyn_into::<web_sys::Request>().ok())
            .filter_map(|r| r.url().rsplit('/').next().and_then(|id| id.parse::<TrackId>().ok()))
            .collect()
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        Vec::new()
    }
}

pub async fn is_downloaded(id: TrackId) -> bool {
    #[cfg(target_arch = "wasm32")]
    {
        use wasm_bindgen_futures::JsFuture;
        let Some(cache) = cache().await else { return false };
        JsFuture::from(cache.match_with_str(&url(id))).await.map(|v| !v.is_undefined()).unwrap_or(false)
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = id;
        false
    }
}

pub async fn remove(id: TrackId) -> bool {
    #[cfg(target_arch = "wasm32")]
    {
        use wasm_bindgen_futures::JsFuture;
        let Some(cache) = cache().await else { return false };
        JsFuture::from(cache.delete_with_str(&url(id))).await.map(|v| v.as_bool().unwrap_or(false)).unwrap_or(false)
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = id;
        false
    }
}
