use api_types::error::{codes, FieldError};

/// One error type for the whole backend. `server` maps each variant to an HTTP status.
#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("login required")]
    Unauthorized,
    #[error("{0}")]
    Forbidden(&'static str),
    #[error("{0} not found")]
    NotFound(&'static str),
    #[error("validation failed")]
    Validation(Vec<FieldError>),
    #[error("{message}")]
    Conflict { code: &'static str, message: String },
    #[error("{message}")]
    BadRequest { code: &'static str, message: String },
    #[error("too many requests")]
    RateLimited { retry_after_secs: u64 },
    #[error("payload too large")]
    PayloadTooLarge,
    #[error("unsupported media type")]
    UnsupportedMedia(String),
    #[error("invalid credentials")]
    InvalidCredentials,
    #[error("internal error: {0}")]
    Internal(String),
}

pub type AppResult<T> = Result<T, AppError>;

impl AppError {
    pub fn internal(err: impl std::fmt::Display) -> Self {
        AppError::Internal(err.to_string())
    }

    pub fn field(field: &str, message: impl Into<String>) -> Self {
        AppError::Validation(vec![FieldError::new(field, message)])
    }

    /// Returns `Err(Validation)` when any rule failed.
    pub fn check(errors: Vec<FieldError>) -> AppResult<()> {
        if errors.is_empty() { Ok(()) } else { Err(AppError::Validation(errors)) }
    }

    pub fn conflict(code: &'static str, message: impl Into<String>) -> Self {
        AppError::Conflict { code, message: message.into() }
    }

    pub fn bad_request(code: &'static str, message: impl Into<String>) -> Self {
        AppError::BadRequest { code, message: message.into() }
    }

    pub fn code(&self) -> &'static str {
        match self {
            AppError::Unauthorized => codes::UNAUTHORIZED,
            AppError::Forbidden(_) => codes::FORBIDDEN,
            AppError::NotFound(_) => codes::NOT_FOUND,
            AppError::Validation(_) => codes::VALIDATION,
            AppError::Conflict { code, .. } | AppError::BadRequest { code, .. } => code,
            AppError::RateLimited { .. } => codes::RATE_LIMITED,
            AppError::PayloadTooLarge => codes::PAYLOAD_TOO_LARGE,
            AppError::UnsupportedMedia(_) => codes::UNSUPPORTED_MEDIA,
            AppError::InvalidCredentials => codes::INVALID_CREDENTIALS,
            AppError::Internal(_) => codes::INTERNAL,
        }
    }

    /// User-facing Indonesian message. Internal details never leak.
    pub fn user_message(&self) -> String {
        match self {
            AppError::Unauthorized => "Masuk dulu ya".into(),
            AppError::Forbidden(m) => (*m).into(),
            AppError::NotFound(what) => format!("{what} tidak ditemukan"),
            AppError::Validation(_) => "Ada isian yang belum benar".into(),
            AppError::Conflict { message, .. } | AppError::BadRequest { message, .. } => message.clone(),
            AppError::RateLimited { .. } => "Terlalu banyak percobaan, tunggu sebentar".into(),
            AppError::PayloadTooLarge => "File terlalu besar".into(),
            AppError::UnsupportedMedia(m) => m.clone(),
            AppError::InvalidCredentials => "Email, username, atau kata sandi salah".into(),
            AppError::Internal(_) => "Ada masalah di server, coba lagi".into(),
        }
    }
}
