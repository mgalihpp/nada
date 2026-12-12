use std::cell::RefCell;
use std::rc::Rc;

use api_types::{AuthResponse, Me};
use futures_util::future::{FutureExt, LocalBoxFuture, Shared};
use serde::de::DeserializeOwned;
use serde::Serialize;

use super::{after_status, After, ApiError, ApiResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    Get,
    Post,
    Put,
    Patch,
    Delete,
}

impl Method {
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    fn as_str(self) -> &'static str {
        match self {
            Method::Get => "GET",
            Method::Post => "POST",
            Method::Put => "PUT",
            Method::Patch => "PATCH",
            Method::Delete => "DELETE",
        }
    }
}

#[derive(Debug, Clone)]
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
pub enum Body {
    None,
    Json(String),
    Bytes(Vec<u8>, String),
}

impl Body {
    pub fn json<B: Serialize + ?Sized>(body: &B) -> Self {
        Body::Json(serde_json::to_string(body).expect("request bodies always serialize"))
    }
}

/// Session changes the client learns about while doing requests.
#[derive(Debug, Clone)]
pub enum SessionEvent {
    Refreshed(Me),
    Ended,
}

type RefreshFuture = Shared<LocalBoxFuture<'static, ApiResult<AuthResponse>>>;

type Listener = Rc<dyn Fn(SessionEvent)>;

thread_local! {
    static TOKEN: RefCell<Option<String>> = const { RefCell::new(None) };
    static LISTENER: RefCell<Option<Listener>> = RefCell::new(None);
    static REFRESH: RefCell<Option<RefreshFuture>> = const { RefCell::new(None) };
}

pub fn access_token() -> Option<String> {
    TOKEN.with(|t| t.borrow().clone())
}

pub fn set_access_token(token: Option<String>) {
    TOKEN.with(|t| *t.borrow_mut() = token);
}

/// The session layer registers here to hear about silent refreshes and session ends.
pub fn set_session_listener(listener: impl Fn(SessionEvent) + 'static) {
    LISTENER.with(|l| *l.borrow_mut() = Some(Rc::new(listener)));
}

fn notify(event: SessionEvent) {
    if let Some(listener) = LISTENER.with(|l| l.borrow().clone()) {
        listener(event);
    }
}

/// Exchanges the refresh cookie for a new access token. Concurrent callers share one request,
/// because the server rotates the refresh token and treats reuse as theft.
pub async fn refresh() -> ApiResult<AuthResponse> {
    let fut = REFRESH.with(|r| {
        let mut slot = r.borrow_mut();
        slot.get_or_insert_with(|| do_refresh().boxed_local().shared()).clone()
    });
    let result = fut.await;
    REFRESH.with(|r| *r.borrow_mut() = None);
    result
}

async fn do_refresh() -> ApiResult<AuthResponse> {
    let (status, text) = transport(Method::Post, "/auth/refresh", &Body::None, None).await?;
    if !(200..300).contains(&status) {
        set_access_token(None);
        return Err(ApiError::from_status(status, &text));
    }
    let auth: AuthResponse = decode(&text)?;
    set_access_token(Some(auth.access_token.clone()));
    notify(SessionEvent::Refreshed(auth.user.clone()));
    Ok(auth)
}

fn end_session() {
    set_access_token(None);
    notify(SessionEvent::Ended);
}

/// Sends a request with the access token, refreshing once on 401. Returns the raw 2xx body.
async fn call(method: Method, path: &str, body: Body) -> ApiResult<String> {
    let mut retried = false;
    loop {
        let (status, text) = transport(method, path, &body, access_token()).await?;
        match after_status(status, path, retried) {
            After::Accept if (200..300).contains(&status) => return Ok(text),
            After::Accept => return Err(ApiError::from_status(status, &text)),
            After::RefreshAndRetry => {
                retried = true;
                match refresh().await {
                    Ok(_) => {}
                    // A dropped connection is not a sign-out; keep the session for the retry.
                    Err(e) if e.is_network() => return Err(e),
                    Err(_) => {
                        end_session();
                        return Err(ApiError::SessionEnded);
                    }
                }
            }
            After::EndSession => {
                end_session();
                return Err(ApiError::SessionEnded);
            }
        }
    }
}

fn decode<T: DeserializeOwned>(text: &str) -> ApiResult<T> {
    serde_json::from_str(text).map_err(|e| ApiError::Decode(e.to_string()))
}

pub(crate) async fn send<T: DeserializeOwned>(method: Method, path: &str, body: Body) -> ApiResult<T> {
    decode(&call(method, path, body).await?)
}

/// For endpoints whose body the app does not need (204s and acknowledgements).
pub(crate) async fn send_unit(method: Method, path: &str, body: Body) -> ApiResult<()> {
    call(method, path, body).await.map(drop)
}

pub(crate) async fn get<T: DeserializeOwned>(path: &str) -> ApiResult<T> {
    send(Method::Get, path, Body::None).await
}

pub(crate) async fn post<T: DeserializeOwned, B: Serialize + ?Sized>(path: &str, body: &B) -> ApiResult<T> {
    send(Method::Post, path, Body::json(body)).await
}

pub(crate) async fn put<T: DeserializeOwned, B: Serialize + ?Sized>(path: &str, body: &B) -> ApiResult<T> {
    send(Method::Put, path, Body::json(body)).await
}

pub(crate) async fn patch<T: DeserializeOwned, B: Serialize + ?Sized>(path: &str, body: &B) -> ApiResult<T> {
    send(Method::Patch, path, Body::json(body)).await
}

pub(crate) async fn delete<T: DeserializeOwned>(path: &str) -> ApiResult<T> {
    send(Method::Delete, path, Body::None).await
}

pub(crate) async fn put_bytes<T: DeserializeOwned>(path: &str, bytes: Vec<u8>, mime: &str) -> ApiResult<T> {
    send(Method::Put, path, Body::Bytes(bytes, mime.to_string())).await
}

#[cfg(target_arch = "wasm32")]
async fn transport(method: Method, path: &str, body: &Body, token: Option<String>) -> ApiResult<(u16, String)> {
    use wasm_bindgen::JsCast;
    use wasm_bindgen_futures::JsFuture;
    use web_sys::{Headers, Request, RequestCredentials, RequestInit, Response};

    let headers = Headers::new().map_err(|_| ApiError::Network)?;
    let set = |k: &str, v: &str| headers.set(k, v).map_err(|_| ApiError::Network);
    set("accept", "application/json")?;
    set(api_types::CSRF_HEADER, api_types::CSRF_VALUE)?;
    if let Some(token) = token {
        set("authorization", &format!("Bearer {token}"))?;
    }
    let init = RequestInit::new();
    init.set_method(method.as_str());
    init.set_credentials(RequestCredentials::SameOrigin);
    match body {
        Body::None => {}
        Body::Json(json) => {
            set("content-type", "application/json")?;
            init.set_body(&wasm_bindgen::JsValue::from_str(json));
        }
        Body::Bytes(bytes, mime) => {
            set("content-type", mime)?;
            init.set_body(&js_sys::Uint8Array::from(bytes.as_slice()).into());
        }
    }
    init.set_headers(&headers);
    let url = format!("{}{path}", api_types::API_PREFIX);
    let request = Request::new_with_str_and_init(&url, &init).map_err(|_| ApiError::Network)?;
    let window = web_sys::window().ok_or(ApiError::Network)?;
    let response: Response = JsFuture::from(window.fetch_with_request(&request))
        .await
        .map_err(|_| ApiError::Network)?
        .dyn_into()
        .map_err(|_| ApiError::Network)?;
    let status = response.status();
    let text = match response.text() {
        Ok(p) => JsFuture::from(p).await.ok().and_then(|v| v.as_string()).unwrap_or_default(),
        Err(_) => String::new(),
    };
    Ok((status, text))
}

#[cfg(not(target_arch = "wasm32"))]
async fn transport(_: Method, _: &str, _: &Body, _: Option<String>) -> ApiResult<(u16, String)> {
    Err(ApiError::Network)
}
