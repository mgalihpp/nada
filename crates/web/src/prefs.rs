//! User settings (theme, text size, motion, playback options). localStorage gives them at once
//! on startup; `/me/settings` is the source of truth once signed in.

use api_types::{Settings, UpdateSettingsRequest};
use dioxus::core::spawn_forever;
use dioxus::prelude::*;
use futures_util::StreamExt;

use crate::platform::{dom, storage};

const KEY: &str = "nada.settings.v1";

#[derive(Clone, Copy)]
pub struct Prefs {
    pub settings: Signal<Settings>,
}

pub fn use_prefs() -> Prefs {
    use_context()
}

impl Prefs {
    pub fn provide() -> Prefs {
        let settings = crate::use_root_signal(|| storage::get::<Settings>(KEY).unwrap_or_default());
        let prefs = use_context_provider(|| Prefs { settings });
        use_effect(move || {
            let s = settings.read();
            dom::apply_prefs(s.theme, s.text_size, s.reduce_motion);
        });
        use_hook(move || {
            let (tx, mut rx) = futures_channel::mpsc::unbounded::<()>();
            let listener = dom::on_system_theme(tx);
            spawn_forever(async move {
                let _keep = listener;
                while rx.next().await.is_some() {
                    let s = prefs.settings.peek();
                    dom::apply_prefs(s.theme, s.text_size, s.reduce_motion);
                }
            });
        });
        prefs
    }

    /// Applies a change at once and saves it; the server copy follows when signed in.
    pub fn update(self, req: UpdateSettingsRequest, signed_in: bool) {
        let mut settings = self.settings;
        let mut next = settings.peek().clone();
        merge(&mut next, &req);
        storage::set(KEY, &next);
        settings.set(next);
        if signed_in {
            spawn_forever(async move {
                if let Ok(saved) = crate::api::me::update_settings(&req).await {
                    storage::set(KEY, &saved);
                    settings.set(saved);
                }
            });
        }
    }

    /// Pulls the server copy after sign-in.
    pub fn load_from_server(self) {
        let mut settings = self.settings;
        spawn_forever(async move {
            if let Ok(saved) = crate::api::me::settings().await {
                storage::set(KEY, &saved);
                settings.set(saved);
            }
        });
    }
}

/// Applies the fields present in `req`.
pub fn merge(s: &mut Settings, req: &UpdateSettingsRequest) {
    if let Some(v) = req.theme {
        s.theme = v;
    }
    if let Some(v) = req.audio_quality {
        s.audio_quality = v;
    }
    if let Some(v) = req.crossfade_sec {
        s.crossfade_sec = v.min(12);
    }
    if let Some(v) = req.normalize_volume {
        s.normalize_volume = v;
    }
    if let Some(v) = req.autoplay_similar {
        s.autoplay_similar = v;
    }
    if let Some(v) = req.text_size {
        s.text_size = v;
    }
    if let Some(v) = req.reduce_motion {
        s.reduce_motion = v;
    }
    if let Some(v) = req.private_session {
        s.private_session = v;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use api_types::{TextSize, Theme};

    #[test]
    fn merge_touches_only_given_fields_and_caps_crossfade() {
        let mut s = Settings::default();
        merge(&mut s, &UpdateSettingsRequest { theme: Some(Theme::Light), crossfade_sec: Some(30), ..Default::default() });
        assert_eq!(s.theme, Theme::Light);
        assert_eq!(s.crossfade_sec, 12);
        assert_eq!(s.text_size, TextSize::Default);
        assert!(s.autoplay_similar);
    }
}
