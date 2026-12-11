use std::net::SocketAddr;
use std::path::PathBuf;

/// Typed configuration from the environment. Startup fails with a clear message when a
/// required variable is missing, so secrets never get silent defaults.
#[derive(Debug, Clone)]
pub struct Config {
    pub database_url: String,
    pub jwt_secret: String,
    pub media_signing_key: String,
    pub access_token_minutes: i64,
    pub refresh_token_days: i64,
    pub media_dir: PathBuf,
    pub bind_addr: SocketAddr,
    pub cors_origins: Vec<String>,
    pub public_base_url: String,
    pub upload_max_bytes: u64,
    pub worker_enabled: bool,
    pub worker_concurrency: usize,
    pub invite_only: bool,
    pub ffmpeg: String,
    pub ffprobe: String,
    /// Built web app (`dx bundle` output) served at `/` when set, for one-process deploys.
    pub web_dist: Option<PathBuf>,
    /// `Secure` flag on the refresh cookie. Off only for plain-HTTP local development.
    pub cookie_secure: bool,
    /// Turns rate limiting off in tests.
    pub rate_limit: bool,
}

#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct ConfigError(String);

fn var(name: &str) -> Option<String> {
    std::env::var(name).ok().map(|v| v.trim().to_owned()).filter(|v| !v.is_empty())
}

fn required(name: &str) -> Result<String, ConfigError> {
    var(name).ok_or_else(|| ConfigError(format!("Variabel {name} wajib diisi di .env (lihat .env.example)")))
}

fn parsed<T: std::str::FromStr>(name: &str, default: T) -> Result<T, ConfigError> {
    match var(name) {
        None => Ok(default),
        Some(v) => v.parse().map_err(|_| ConfigError(format!("Nilai {name} tidak valid: {v}"))),
    }
}

impl Config {
    pub fn from_env() -> Result<Self, ConfigError> {
        let jwt_secret = required("JWT_SECRET")?;
        let media_signing_key = required("MEDIA_SIGNING_KEY")?;
        if jwt_secret.len() < 32 || media_signing_key.len() < 32 {
            return Err(ConfigError("JWT_SECRET dan MEDIA_SIGNING_KEY minimal 32 karakter".into()));
        }
        if jwt_secret == media_signing_key {
            return Err(ConfigError("JWT_SECRET dan MEDIA_SIGNING_KEY harus berbeda".into()));
        }
        let public_base_url = var("PUBLIC_BASE_URL").unwrap_or_else(|| "http://localhost:3000".into());
        Ok(Self {
            database_url: required("DATABASE_URL")?,
            jwt_secret,
            media_signing_key,
            access_token_minutes: parsed("ACCESS_TOKEN_MINUTES", 15)?,
            refresh_token_days: parsed("REFRESH_TOKEN_DAYS", 30)?,
            media_dir: PathBuf::from(var("MEDIA_DIR").unwrap_or_else(|| "./data/media".into())),
            bind_addr: parsed("BIND_ADDR", SocketAddr::from(([127, 0, 0, 1], 3000)))?,
            cors_origins: var("CORS_ORIGINS")
                .unwrap_or_else(|| "http://localhost:8080".into())
                .split(',')
                .map(|s| s.trim().to_owned())
                .filter(|s| !s.is_empty())
                .collect(),
            cookie_secure: parsed("COOKIE_SECURE", public_base_url.starts_with("https://"))?,
            public_base_url,
            upload_max_bytes: parsed::<u64>("UPLOAD_MAX_MB", 100)? * 1024 * 1024,
            worker_enabled: var("NADA_WORKER").is_none_or(|v| v != "off"),
            worker_concurrency: parsed("WORKER_CONCURRENCY", 2)?,
            invite_only: var("REGISTRATION").is_none_or(|v| v != "open"),
            ffmpeg: var("FFMPEG_PATH").unwrap_or_else(|| "ffmpeg".into()),
            ffprobe: var("FFPROBE_PATH").unwrap_or_else(|| "ffprobe".into()),
            web_dist: var("WEB_DIST").map(PathBuf::from),
            rate_limit: parsed("RATE_LIMIT", true)?,
        })
    }
}
