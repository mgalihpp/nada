//! Every browser API the app touches lives here: audio, Media Session, storage, XHR upload,
//! window listeners, clipboard, vibration, the service worker. Screens never call web-sys.
//! Native builds (for `cargo test`) get inert stand-ins.

pub mod audio;
pub mod dom;
pub mod gesture;
pub mod media_session;
pub mod offline;
pub mod storage;
pub mod upload;
pub mod a_clock;

/// Milliseconds since the epoch.
pub fn now_ms() -> f64 {
    #[cfg(target_arch = "wasm32")]
    {
        js_sys::Date::now()
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs_f64() * 1000.0).unwrap_or(0.0)
    }
}

/// Seed for shuffling and device ids.
pub fn random_seed() -> u64 {
    #[cfg(target_arch = "wasm32")]
    {
        let hi = (js_sys::Math::random() * u32::MAX as f64) as u64;
        let lo = (js_sys::Math::random() * u32::MAX as f64) as u64;
        (hi << 32) ^ lo ^ now_ms() as u64
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        now_ms() as u64 | 1
    }
}

pub async fn sleep(ms: u32) {
    #[cfg(target_arch = "wasm32")]
    gloo_timers::future::TimeoutFuture::new(ms).await;
    #[cfg(not(target_arch = "wasm32"))]
    let _ = ms;
}

/// Seconds since the epoch, for comparing against API timestamps.
pub fn now_unix() -> i64 {
    (now_ms() / 1000.0) as i64
}
