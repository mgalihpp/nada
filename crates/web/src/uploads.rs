//! Upload queue (D11/M19, PRD flow 5). It lives at app level so files keep uploading and
//! processing while the user browses elsewhere. Each file walks one `Phase` machine:
//! picked file -> upload session -> XHR transfer -> details -> processing -> ready or failed.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use api_types::validate::{self, UPLOAD_MAX_BYTES_DEFAULT};
use api_types::*;
use dioxus::core::spawn_forever;
use dioxus::prelude::*;
use futures_util::StreamExt;

use crate::platform::upload::{PickedFile, UploadEvent, UploadHandle};
use crate::store::Store;
use crate::ui::toast::Toaster;

#[derive(Debug, Clone, PartialEq)]
pub enum Phase {
    /// Refused before any request (wrong format, too big).
    Rejected(String),
    Sending { sent: u64, total: u64 },
    /// File is on the server; waiting for the user to save the details.
    Uploaded,
    Saving,
    Processing,
    Ready(TrackId),
    Failed(String),
}

impl Phase {
    pub fn awaiting_details(&self) -> bool {
        matches!(self, Phase::Sending { .. } | Phase::Uploaded)
    }
    /// Closing the tab now would lose work: the transfer, the unsaved details, or the save.
    /// Processing runs on the server and survives it.
    pub fn lost_on_unload(&self) -> bool {
        self.awaiting_details() || matches!(self, Phase::Saving)
    }
    pub fn finished(&self) -> bool {
        matches!(self, Phase::Rejected(_) | Phase::Ready(_) | Phase::Failed(_))
    }
}

/// What the user types for one file. Visibility starts private (PRD: upload default private).
#[derive(Debug, Clone, PartialEq)]
pub struct Details {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub category: String,
    pub track_no: String,
    pub year: String,
    pub lyrics: String,
    pub visibility: Visibility,
    pub rights: bool,
}

impl Details {
    pub fn for_file(name: &str) -> Details {
        Details {
            title: title_from_filename(name),
            artist: String::new(),
            album: String::new(),
            category: String::new(),
            track_no: String::new(),
            year: String::new(),
            lyrics: String::new(),
            visibility: Visibility::Private,
            rights: false,
        }
    }

    /// A required field is still empty: no title, or public without the rights confirmation.
    pub fn missing_required(&self) -> bool {
        self.title.trim().is_empty() || (self.visibility == Visibility::Public && !self.rights)
    }

    /// Request body, or the field errors that stop it.
    pub fn to_input(&self) -> Result<TrackMetadataInput, Vec<FieldError>> {
        let mut errs = Vec::new();
        let opt = |s: &str| (!s.trim().is_empty()).then(|| s.trim().to_string());
        if self.title.trim().is_empty() {
            errs.push(FieldError::new("title", "Judul wajib diisi"));
        }
        let track_no = match self.track_no.trim() {
            "" => None,
            n => match n.parse::<u32>() {
                Ok(v) if v > 0 => Some(v),
                _ => {
                    errs.push(FieldError::new("track_no", "Nomor lagu harus angka"));
                    None
                }
            },
        };
        let year = match self.year.trim() {
            "" => None,
            y => match y.parse::<i32>() {
                Ok(v) if api_types::validate::year("year", v).is_none() => Some(v),
                _ => {
                    errs.push(FieldError::new("year", "Tahun 4 angka, misalnya 2024"));
                    None
                }
            },
        };
        if self.visibility == Visibility::Public && !self.rights {
            errs.push(FieldError::new("rights_confirmed", "Centang dulu kalau kamu pemilik hak lagu ini"));
        }
        if !errs.is_empty() {
            return Err(errs);
        }
        Ok(TrackMetadataInput {
            title: opt(&self.title),
            artist: opt(&self.artist),
            album: opt(&self.album),
            category: opt(&self.category),
            track_no,
            year,
            lyrics_lrc: opt(&self.lyrics),
            visibility: Some(self.visibility),
            rights_confirmed: self.visibility == Visibility::Public && self.rights,
        })
    }
}

/// "senja_di-braga (final).mp3" -> "senja di braga (final)".
pub fn title_from_filename(name: &str) -> String {
    let stem = name.rsplit_once('.').map_or(name, |(s, _)| s);
    stem.replace(['_', '-'], " ").split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Client-side check matching the server rules, worded like the design.
pub fn check_file(name: &str, size: u64) -> Result<(), String> {
    if validate::audio_filename(name).is_some() {
        return Err(
            "Format file ini belum bisa dipakai. Pakai MP3, M4A, FLAC, WAV, atau OGG".into(),
        );
    }
    if size == 0 {
        return Err("File-nya kosong".into());
    }
    if size > UPLOAD_MAX_BYTES_DEFAULT {
        return Err("File-nya lebih dari 100 MB".into());
    }
    Ok(())
}

/// Whether the LRC text has timestamps the player can sync, for the hint under the field.
pub fn lyrics_synced(text: &str) -> Option<bool> {
    (!text.trim().is_empty()).then(|| api_types::lrc::parse_lrc(text).is_ok_and(|l| !l.is_empty()))
}

#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub key: u64,
    pub name: String,
    pub size: u64,
    pub upload: Option<UploadId>,
    pub phase: Phase,
    pub details: Details,
    pub cover_url: Option<String>,
    pub started_ms: f64,
}

#[derive(Clone, Copy)]
pub struct Uploads {
    items: Signal<Vec<Item>>,
    next: Signal<u64>,
    selected: Signal<Option<u64>>,
    store: Store,
    toaster: Toaster,
}

thread_local! {
    static HANDLES: RefCell<HashMap<u64, Rc<UploadHandle>>> = RefCell::new(HashMap::new());
}

impl Uploads {
    pub fn provide(store: Store, toaster: Toaster) -> Uploads {
        let items = crate::use_root_signal(Vec::new);
        let next = crate::use_root_signal(|| 1);
        let selected = crate::use_root_signal(|| None);
        use_context_provider(|| Uploads { items, next, selected, store, toaster })
    }

    pub fn items(&self) -> Vec<Item> {
        self.items.read().clone()
    }

    pub fn selected(&self) -> Option<Item> {
        let key = (self.selected)()?;
        self.items.read().iter().find(|i| i.key == key).cloned()
    }

    /// Seconds left for a transfer, from the average rate so far.
    pub fn eta(item: &Item) -> Option<f64> {
        let Phase::Sending { sent, total } = item.phase else { return None };
        let elapsed = (crate::platform::now_ms() - item.started_ms) / 1000.0;
        (sent > 0 && elapsed > 0.5).then(|| (total - sent) as f64 * elapsed / sent as f64)
    }

    pub fn select(mut self, key: u64) {
        self.selected.set(Some(key));
    }

    /// Files still uploading or processing, for the shell indicator.
    pub fn active(&self) -> usize {
        self.items.read().iter().filter(|i| !i.phase.finished() && i.phase != Phase::Uploaded).count()
    }

    fn update(mut self, key: u64, f: impl FnOnce(&mut Item)) {
        if let Some(item) = self.items.write().iter_mut().find(|i| i.key == key) {
            f(item);
        }
    }

    pub fn set_details(self, key: u64, details: Details) {
        self.update(key, |i| i.details = details);
    }

    pub fn add(mut self, files: Vec<PickedFile>) {
        for file in files {
            let key = *self.next.peek();
            self.next.set(key + 1);
            let phase = match check_file(&file.name, file.size) {
                Ok(()) => Phase::Sending { sent: 0, total: file.size },
                Err(why) => Phase::Rejected(why),
            };
            let start = !phase.finished();
            self.items.write().push(Item {
                key,
                name: file.name.clone(),
                size: file.size,
                upload: None,
                phase,
                details: Details::for_file(&file.name),
                cover_url: None,
                started_ms: crate::platform::now_ms(),
            });
            if start && !self.selected().is_some_and(|i| i.phase.awaiting_details()) {
                self.selected.set(Some(key));
            }
            if start {
                self.send(key, file);
            }
        }
    }

    /// Brings back an upload left unfinished in an earlier visit (listed in "Upload kamu").
    /// With `file` the transfer runs again into the same session; without, the file is
    /// already on the server and only the details are missing.
    pub fn resume(mut self, status: &UploadStatus, file: Option<PickedFile>) {
        if let Some(key) = self.items.peek().iter().find(|i| i.upload == Some(status.id)).map(|i| i.key) {
            self.selected.set(Some(key));
            return;
        }
        let key = *self.next.peek();
        self.next.set(key + 1);
        let phase = match file {
            Some(_) => Phase::Sending { sent: 0, total: status.size_bytes },
            None => Phase::Uploaded,
        };
        self.items.write().push(Item {
            key,
            name: status.filename.clone(),
            size: status.size_bytes,
            upload: Some(status.id),
            phase,
            details: Details::for_file(&status.filename),
            cover_url: None,
            started_ms: crate::platform::now_ms(),
        });
        self.selected.set(Some(key));
        if let Some(file) = file {
            let id = status.id;
            spawn_forever(async move { self.transfer(key, id, file).await });
        }
    }

    fn send(self, key: u64, file: PickedFile) {
        spawn_forever(async move {
            let req = CreateUploadRequest { filename: file.name.clone(), size_bytes: file.size, mime: file.mime.clone() };
            let session = match crate::api::uploads::create(&req).await {
                Ok(s) => s,
                Err(e) => return self.update(key, |i| i.phase = Phase::Rejected(e.message())),
            };
            self.update(key, |i| i.upload = Some(session.id));
            self.transfer(key, session.id, file).await;
        });
    }

    /// Sends the file into an existing session and moves the item along as it goes.
    async fn transfer(self, key: u64, id: UploadId, file: PickedFile) {
        let (tx, mut rx) = futures_channel::mpsc::unbounded();
        let Some(handle) = crate::platform::upload::put_file(id, &file, tx) else {
            return self.update(key, |i| i.phase = Phase::Failed("Upload belum bisa mulai. Coba pilih filenya lagi".into()));
        };
        HANDLES.with(|h| h.borrow_mut().insert(key, Rc::new(handle)));
        while let Some(ev) = rx.next().await {
            match ev {
                UploadEvent::Progress { sent, total } => self.update(key, |i| {
                    if matches!(i.phase, Phase::Sending { .. }) {
                        i.phase = Phase::Sending { sent, total };
                    }
                }),
                UploadEvent::Done(result) => {
                    HANDLES.with(|h| h.borrow_mut().remove(&key));
                    match *result {
                        Ok(_) => self.update(key, |i| {
                            if matches!(i.phase, Phase::Sending { .. }) {
                                i.phase = Phase::Uploaded;
                            }
                        }),
                        Err(e) => self.update(key, |i| i.phase = Phase::Failed(e.message())),
                    }
                    break;
                }
            }
        }
    }

    /// Stops the transfer, drops the server session and forgets the file.
    pub fn cancel(mut self, key: u64) {
        if let Some(handle) = HANDLES.with(|h| h.borrow_mut().remove(&key)) {
            handle.abort();
        }
        let upload = self.items.peek().iter().find(|i| i.key == key).and_then(|i| i.upload);
        let ready = matches!(self.items.peek().iter().find(|i| i.key == key).map(|i| &i.phase), Some(Phase::Ready(_)));
        self.items.write().retain(|i| i.key != key);
        if *self.selected.peek() == Some(key) {
            let first = self.items.peek().iter().find(|i| !i.phase.finished()).map(|i| i.key);
            self.selected.set(first);
        }
        if let (Some(id), false) = (upload, ready) {
            spawn_forever(async move {
                let _ = crate::api::uploads::cancel(id).await;
            });
        }
    }

    /// Removes finished rows (ready, failed, rejected) from the list.
    pub fn clear_finished(mut self) {
        self.items.write().retain(|i| !i.phase.finished());
    }

    pub fn set_cover(self, key: u64, file: PickedFile) {
        let Some(id) = self.items.peek().iter().find(|i| i.key == key).and_then(|i| i.upload) else { return };
        let previous = self.items.peek().iter().find(|i| i.key == key).and_then(|i| i.cover_url.clone());
        if let Some(local) = crate::platform::upload::preview_url(&file) {
            self.update(key, |i| i.cover_url = Some(local));
        }
        spawn_forever(async move {
            let sent = match crate::platform::upload::read_bytes(&file).await {
                Some(bytes) => crate::api::uploads::put_cover(id, bytes, &file.mime).await.is_ok(),
                None => false,
            };
            if !sent {
                self.update(key, |i| i.cover_url = previous);
                self.toaster.error("Sampul nggak bisa diunggah. Coba pilih gambar lain.");
            }
        });
    }

    /// Saves details for every uploaded file. Returns the field errors per file that stopped it.
    pub fn save_all(self) -> Vec<(u64, Vec<FieldError>)> {
        let mut blocked = Vec::new();
        let ready: Vec<(u64, UploadId, TrackMetadataInput)> = self
            .items
            .peek()
            .iter()
            .filter(|i| i.phase == Phase::Uploaded)
            .filter_map(|i| match (i.upload, i.details.to_input()) {
                (Some(id), Ok(input)) => Some((i.key, id, input)),
                (_, Err(errs)) => {
                    blocked.push((i.key, errs));
                    None
                }
                _ => None,
            })
            .collect();
        for (key, id, input) in ready {
            self.update(key, |i| i.phase = Phase::Saving);
            spawn_forever(async move {
                match crate::api::uploads::complete(id, &input).await {
                    Ok(_) => {
                        self.update(key, |i| i.phase = Phase::Processing);
                        self.poll(key, id).await;
                    }
                    Err(e) => {
                        self.update(key, |i| i.phase = Phase::Uploaded);
                        self.toaster.error(e.message());
                    }
                }
            });
        }
        blocked
    }

    pub fn retry(self, key: u64) {
        let Some(id) = self.items.peek().iter().find(|i| i.key == key).and_then(|i| i.upload) else { return };
        spawn_forever(async move {
            if crate::api::uploads::retry(id).await.is_ok() {
                self.update(key, |i| i.phase = Phase::Processing);
                self.poll(key, id).await;
            }
        });
    }

    /// PRD flow 5: ask every 3 s until the worker finishes.
    async fn poll(self, key: u64, id: UploadId) {
        loop {
            crate::platform::sleep(3_000).await;
            match crate::api::uploads::status(id).await {
                Ok(s) if s.status == TrackStatus::Ready => {
                    self.update(key, |i| i.phase = Phase::Ready(s.track_id));
                    self.store.invalidate();
                    self.toaster.info(format!("“{}” siap diputar", s.track.map(|t| t.title).unwrap_or(s.filename)));
                    return;
                }
                Ok(s) if s.status == TrackStatus::Failed => {
                    let why = s.fail_reason.unwrap_or_else(|| {
                        "Lagu ini belum bisa disiapin. Coba lagi, atau pakai file lain".into()
                    });
                    return self.update(key, |i| i.phase = Phase::Failed(why));
                }
                Ok(_) => {}
                Err(_) if !self.items.peek().iter().any(|i| i.key == key) => return,
                Err(_) => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn title_comes_from_the_filename() {
        assert_eq!(title_from_filename("senja_di-braga.mp3"), "senja di braga");
        assert_eq!(title_from_filename("rekaman  hp (final).flac"), "rekaman hp (final)");
        assert_eq!(title_from_filename("tanpa-ekstensi"), "tanpa ekstensi");
    }

    #[test]
    fn leaving_the_tab_is_guarded_until_details_are_saved() {
        assert!(Phase::Sending { sent: 1, total: 2 }.lost_on_unload());
        assert!(Phase::Uploaded.lost_on_unload());
        assert!(Phase::Saving.lost_on_unload());
        assert!(!Phase::Processing.lost_on_unload());
        assert!(!Phase::Rejected("x".into()).lost_on_unload());
    }

    #[test]
    fn required_fields_are_the_title_and_public_rights() {
        let mut d = Details::for_file("lagu.mp3");
        assert!(!d.missing_required());
        d.visibility = Visibility::Public;
        assert!(d.missing_required());
        d.rights = true;
        assert!(!d.missing_required());
        d.title = "  ".into();
        assert!(d.missing_required());
    }

    #[test]
    fn files_are_checked_like_the_server() {
        assert!(check_file("a.mp3", 10).is_ok());
        assert!(check_file("A.FLAC", 10).is_ok());
        assert_eq!(check_file("rekaman-hp.amr", 10), Err("Format file ini belum bisa dipakai. Pakai MP3, M4A, FLAC, WAV, atau OGG".into()));
        assert_eq!(check_file("a.wav", 0), Err("File-nya kosong".into()));
        assert_eq!(check_file("a.ogg", UPLOAD_MAX_BYTES_DEFAULT + 1), Err("File-nya lebih dari 100 MB".into()));
    }

    #[test]
    fn details_need_a_title_and_rights_for_public() {
        let mut d = Details::for_file("lagu.mp3");
        assert_eq!(d.visibility, Visibility::Private);
        let input = d.to_input().unwrap();
        assert_eq!(input.title.as_deref(), Some("lagu"));
        assert!(!input.rights_confirmed);

        d.title = "  ".into();
        d.track_no = "x".into();
        d.year = "24".into();
        d.visibility = Visibility::Public;
        let fields: Vec<String> = d.to_input().unwrap_err().into_iter().map(|e| e.field).collect();
        assert_eq!(fields, ["title", "track_no", "year", "rights_confirmed"]);

        d.title = "Senja".into();
        d.track_no = "3".into();
        d.year = " 2024 ".into();
        d.rights = true;
        let input = d.to_input().unwrap();
        assert_eq!((input.track_no, input.year, input.rights_confirmed), (Some(3), Some(2024), true));
    }

    #[test]
    fn lyrics_hint_tells_synced_from_plain() {
        assert_eq!(lyrics_synced(""), None);
        assert_eq!(lyrics_synced("[00:12.40] Lampu jalan"), Some(true));
        assert_eq!(lyrics_synced("cuma teks biasa"), Some(false));
    }
}
