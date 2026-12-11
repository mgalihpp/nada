use argon2::{Argon2, PasswordHasher, PasswordVerifier};
use nada_core::{AppError, AppResult};

/// Verifying against this keeps login timing equal when the user does not exist.
static DUMMY_HASH: std::sync::LazyLock<String> = std::sync::LazyLock::new(|| {
    Argon2::default().hash_password(b"nada-dummy-password").expect("argon2 hash").to_string()
});

/// Argon2id with default parameters, PHC string. Runs on the blocking pool.
pub async fn hash(password: String) -> AppResult<String> {
    tokio::task::spawn_blocking(move || {
        Argon2::default().hash_password(password.as_bytes()).map(|h| h.to_string()).map_err(AppError::internal)
    })
    .await
    .map_err(AppError::internal)?
}

pub async fn verify(password: String, hash: Option<String>) -> bool {
    tokio::task::spawn_blocking(move || {
        let target = hash.as_deref().unwrap_or(DUMMY_HASH.as_str());
        let ok = Argon2::default().verify_password(password.as_bytes(), target).is_ok();
        ok && hash.is_some()
    })
    .await
    .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    #[tokio::test]
    async fn hash_round_trip() {
        let h = super::hash("senja-di-braga".into()).await.unwrap();
        assert!(h.starts_with("$argon2id$"));
        assert!(super::verify("senja-di-braga".into(), Some(h.clone())).await);
        assert!(!super::verify("salah".into(), Some(h)).await);
        assert!(!super::verify("apa saja".into(), None).await);
    }
}
