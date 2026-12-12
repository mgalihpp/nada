use api_types::{ErrorBody, ErrorDetail, FieldError};

/// Failure of an API call, with the server's `ErrorBody` fields exposed for forms.
#[derive(Debug, Clone, PartialEq)]
pub enum ApiError {
    /// The browser is offline or the server could not be reached.
    Network,
    /// The server answered with a non-2xx status.
    Status { status: u16, detail: ErrorDetail },
    /// The body did not match the expected type.
    Decode(String),
    /// Refresh failed after a 401; the app is going to the login page.
    SessionEnded,
}

impl ApiError {
    pub(crate) fn from_status(status: u16, body: &str) -> Self {
        let detail = serde_json::from_str::<ErrorBody>(body).map(|b| b.error).unwrap_or_else(|_| ErrorDetail {
            code: default_code(status).to_string(),
            message: String::new(),
            fields: Vec::new(),
        });
        ApiError::Status { status, detail }
    }

    pub fn status(&self) -> Option<u16> {
        match self {
            ApiError::Status { status, .. } => Some(*status),
            _ => None,
        }
    }

    /// Machine code such as `invalid_credentials` (see `api_types::error::codes`).
    pub fn code(&self) -> &str {
        match self {
            ApiError::Network => "network",
            ApiError::Status { detail, .. } => &detail.code,
            ApiError::Decode(_) => "decode",
            ApiError::SessionEnded => api_types::error::codes::UNAUTHORIZED,
        }
    }

    pub fn is(&self, code: &str) -> bool {
        self.code() == code
    }

    pub fn is_not_found(&self) -> bool {
        self.status() == Some(404)
    }

    pub fn is_network(&self) -> bool {
        matches!(self, ApiError::Network)
    }

    /// Per-field validation messages, for showing under form inputs.
    pub fn fields(&self) -> &[FieldError] {
        match self {
            ApiError::Status { detail, .. } => &detail.fields,
            _ => &[],
        }
    }

    pub fn field(&self, name: &str) -> Option<&str> {
        self.fields().iter().find(|f| f.field == name).map(|f| f.message.as_str())
    }

    /// Text to show the user, in the app's voice.
    pub fn message(&self) -> String {
        match self {
            ApiError::Network => "Nada nggak bisa tersambung. Cek koneksi kamu.".into(),
            ApiError::Status { detail, .. } if !detail.message.is_empty() => detail.message.clone(),
            ApiError::Status { status, .. } => match status {
                404 => "Nggak ketemu.".into(),
                403 => "Kamu nggak punya akses ke sini.".into(),
                429 => "Terlalu sering. Coba lagi sebentar.".into(),
                500.. => "Nada lagi gangguan. Coba lagi nanti.".into(),
                _ => "Ada yang salah. Coba lagi.".into(),
            },
            ApiError::Decode(_) => "Ada yang nggak beres. Coba muat ulang halaman.".into(),
            ApiError::SessionEnded => "Sesi kamu habis. Masuk lagi, ya.".into(),
        }
    }
}

impl std::fmt::Display for ApiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message())
    }
}

fn default_code(status: u16) -> &'static str {
    use api_types::error::codes::*;
    match status {
        401 => UNAUTHORIZED,
        403 => FORBIDDEN,
        404 => NOT_FOUND,
        409 => CONFLICT,
        413 => PAYLOAD_TOO_LARGE,
        415 => UNSUPPORTED_MEDIA,
        422 | 400 => VALIDATION,
        429 => RATE_LIMITED,
        _ => INTERNAL,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_error_body_and_exposes_fields() {
        let body = r#"{"error":{"code":"validation_failed","message":"Cek lagi isian kamu","fields":[{"field":"username","message":"Username sudah dipakai"}]}}"#;
        let e = ApiError::from_status(422, body);
        assert!(e.is(api_types::error::codes::VALIDATION));
        assert_eq!(e.field("username"), Some("Username sudah dipakai"));
        assert_eq!(e.field("email"), None);
        assert_eq!(e.message(), "Cek lagi isian kamu");
    }

    #[test]
    fn non_json_bodies_get_a_code_from_the_status() {
        let e = ApiError::from_status(404, "");
        assert!(e.is_not_found());
        assert_eq!(e.code(), "not_found");
        assert_eq!(e.message(), "Nggak ketemu.");
        assert_eq!(ApiError::from_status(502, "Bad Gateway").message(), "Nada lagi gangguan. Coba lagi nanti.");
    }
}
