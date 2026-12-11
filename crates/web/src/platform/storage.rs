//! localStorage as typed JSON. Failures (private mode, quota) are ignored on purpose: storage is
//! a convenience, never the source of truth.

use serde::de::DeserializeOwned;
use serde::Serialize;

pub fn get<T: DeserializeOwned>(key: &str) -> Option<T> {
    serde_json::from_str(&get_string(key)?).ok()
}

pub fn set<T: Serialize + ?Sized>(key: &str, value: &T) {
    if let Ok(json) = serde_json::to_string(value) {
        set_string(key, &json);
    }
}

#[cfg(target_arch = "wasm32")]
fn store() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok()?
}

#[cfg(target_arch = "wasm32")]
pub fn get_string(key: &str) -> Option<String> {
    store()?.get_item(key).ok()?
}

#[cfg(target_arch = "wasm32")]
pub fn set_string(key: &str, value: &str) {
    if let Some(s) = store() {
        let _ = s.set_item(key, value);
    }
}

#[cfg(target_arch = "wasm32")]
pub fn remove(key: &str) {
    if let Some(s) = store() {
        let _ = s.remove_item(key);
    }
}

#[cfg(not(target_arch = "wasm32"))]
thread_local! {
    static MEM: std::cell::RefCell<std::collections::HashMap<String, String>> = Default::default();
}

#[cfg(not(target_arch = "wasm32"))]
pub fn get_string(key: &str) -> Option<String> {
    MEM.with(|m| m.borrow().get(key).cloned())
}

#[cfg(not(target_arch = "wasm32"))]
pub fn set_string(key: &str, value: &str) {
    MEM.with(|m| m.borrow_mut().insert(key.to_string(), value.to_string()));
}

#[cfg(not(target_arch = "wasm32"))]
pub fn remove(key: &str) {
    MEM.with(|m| m.borrow_mut().remove(key));
}
