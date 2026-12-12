//! Raw file upload over XHR so each file shows progress and can be cancelled (fetch has no
//! upload progress). The caller owns the returned handle; `abort()` cancels.

use api_types::{UploadId, UploadStatus};
use futures_channel::mpsc::UnboundedSender;

use crate::api::ApiError;

#[derive(Debug, Clone, PartialEq)]
pub enum UploadEvent {
    Progress { sent: u64, total: u64 },
    Done(Box<Result<UploadStatus, ApiError>>),
}

/// A file picked by the user, opaque outside the platform layer.
#[derive(Clone)]
pub struct PickedFile {
    #[cfg(target_arch = "wasm32")]
    pub(crate) file: web_sys::File,
    pub name: String,
    pub size: u64,
    pub mime: String,
}

impl std::fmt::Debug for PickedFile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PickedFile").field("name", &self.name).field("size", &self.size).field("mime", &self.mime).finish()
    }
}

impl PartialEq for PickedFile {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name && self.size == other.size && self.mime == other.mime
    }
}

pub struct UploadHandle {
    #[cfg(target_arch = "wasm32")]
    xhr: web_sys::XmlHttpRequest,
    #[cfg(target_arch = "wasm32")]
    _closures: Vec<wasm_bindgen::closure::Closure<dyn FnMut(web_sys::Event)>>,
}

impl UploadHandle {
    pub fn abort(&self) {
        #[cfg(target_arch = "wasm32")]
        let _ = self.xhr.abort();
    }
}

/// Files from a Dioxus `onchange`/`ondrop` event, read through web-sys.
#[cfg(target_arch = "wasm32")]
pub fn files_from_list(list: &web_sys::FileList) -> Vec<PickedFile> {
    (0..list.length())
        .filter_map(|i| list.get(i))
        .map(|file| PickedFile { name: file.name(), size: file.size() as u64, mime: file.type_(), file })
        .collect()
}

/// Reads the files of an `<input type=file>` by element id.
pub fn files_of_input(id: &str) -> Vec<PickedFile> {
    #[cfg(target_arch = "wasm32")]
    {
        use wasm_bindgen::JsCast;
        web_sys::window()
            .and_then(|w| w.document())
            .and_then(|d| d.get_element_by_id(id))
            .and_then(|e| e.dyn_into::<web_sys::HtmlInputElement>().ok())
            .and_then(|i| i.files())
            .map(|l| files_from_list(&l))
            .unwrap_or_default()
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = id;
        Vec::new()
    }
}

/// Files dropped on a drop zone.
pub fn files_of_drop(e: &dioxus::prelude::DragData) -> Vec<PickedFile> {
    #[cfg(target_arch = "wasm32")]
    {
        e.downcast::<web_sys::DragEvent>()
            .and_then(|d| d.data_transfer())
            .and_then(|t| t.files())
            .map(|l| files_from_list(&l))
            .unwrap_or_default()
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = e;
        Vec::new()
    }
}

/// PUTs the file to `/uploads/{id}/file` with the current access token.
pub fn put_file(id: UploadId, file: &PickedFile, tx: UnboundedSender<UploadEvent>) -> Option<UploadHandle> {
    #[cfg(target_arch = "wasm32")]
    {
        use wasm_bindgen::closure::Closure;
        use wasm_bindgen::JsCast;
        use web_sys::{ProgressEvent, XmlHttpRequest};

        let xhr = XmlHttpRequest::new().ok()?;
        xhr.open("PUT", &crate::api::uploads::file_url(id)).ok()?;
        if let Some(token) = crate::api::access_token() {
            xhr.set_request_header("authorization", &format!("Bearer {token}")).ok()?;
        }
        xhr.set_request_header("content-type", if file.mime.is_empty() { "application/octet-stream" } else { &file.mime }).ok()?;
        let mut closures = Vec::new();

        let t = tx.clone();
        let progress = Closure::<dyn FnMut(web_sys::Event)>::new(move |ev: web_sys::Event| {
            if let Some(p) = ev.dyn_ref::<ProgressEvent>() {
                let _ = t.unbounded_send(UploadEvent::Progress { sent: p.loaded() as u64, total: p.total() as u64 });
            }
        });
        xhr.upload().ok()?.add_event_listener_with_callback("progress", progress.as_ref().unchecked_ref()).ok()?;
        closures.push(progress);

        let x2 = xhr.clone();
        let t = tx.clone();
        let done = Closure::<dyn FnMut(web_sys::Event)>::new(move |_| {
            let status = x2.status().unwrap_or(0);
            let body = x2.response_text().ok().flatten().unwrap_or_default();
            let result = if (200..300).contains(&status) {
                serde_json::from_str::<UploadStatus>(&body).map_err(|e| ApiError::Decode(e.to_string()))
            } else {
                Err(ApiError::from_status(status, &body))
            };
            let _ = t.unbounded_send(UploadEvent::Done(Box::new(result)));
        });
        xhr.add_event_listener_with_callback("load", done.as_ref().unchecked_ref()).ok()?;
        closures.push(done);

        let t = tx;
        let failed = Closure::<dyn FnMut(web_sys::Event)>::new(move |_| {
            let _ = t.unbounded_send(UploadEvent::Done(Box::new(Err(ApiError::Network))));
        });
        xhr.add_event_listener_with_callback("error", failed.as_ref().unchecked_ref()).ok()?;
        xhr.add_event_listener_with_callback("abort", failed.as_ref().unchecked_ref()).ok()?;
        closures.push(failed);

        xhr.send_with_opt_blob(Some(&file.file)).ok()?;
        Some(UploadHandle { xhr, _closures: closures })
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = (id, file, tx);
        None
    }
}

/// Reads a small file (cover, avatar) fully into memory.
pub async fn read_bytes(file: &PickedFile) -> Option<Vec<u8>> {
    #[cfg(target_arch = "wasm32")]
    {
        let buf = wasm_bindgen_futures::JsFuture::from(file.file.array_buffer()).await.ok()?;
        Some(js_sys::Uint8Array::new(&buf).to_vec())
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = file;
        None
    }
}

/// A local `blob:` URL to preview a picked image before (and after) it is sent.
pub fn preview_url(file: &PickedFile) -> Option<String> {
    #[cfg(target_arch = "wasm32")]
    {
        web_sys::Url::create_object_url_with_blob(&file.file).ok()
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = file;
        None
    }
}
