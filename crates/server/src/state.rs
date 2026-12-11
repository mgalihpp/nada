use std::ops::Deref;
use std::sync::Arc;

use nada_core::media::UrlSigner;
use nada_db::PgPool;
use nada_storage::{LocalDiskStorage, Signer, Storage};

use crate::auth::jwt::JwtKeys;
use crate::config::Config;

#[derive(Clone)]
pub struct AppState(Arc<Inner>);

pub struct Inner {
    pub config: Config,
    pub db: PgPool,
    pub storage: Arc<LocalDiskStorage>,
    pub signer: Arc<Signer>,
    pub jwt: JwtKeys,
    /// Search results per (user, type, query, cursor), 60 s.
    pub search_cache: moka::future::Cache<String, Arc<api_types::SearchResults>>,
}

impl Deref for AppState {
    type Target = Inner;
    fn deref(&self) -> &Inner {
        &self.0
    }
}

impl AppState {
    pub fn new(config: Config, db: PgPool) -> std::io::Result<Self> {
        let storage = Arc::new(LocalDiskStorage::new(&config.media_dir)?);
        let signer = Arc::new(Signer::new(config.media_signing_key.as_bytes(), &config.public_base_url));
        let jwt = JwtKeys::new(config.jwt_secret.as_bytes(), config.access_token_minutes);
        let search_cache = moka::future::Cache::builder()
            .max_capacity(2_000)
            .time_to_live(std::time::Duration::from_secs(60))
            .build();
        Ok(Self(Arc::new(Inner { config, db, storage, signer, jwt, search_cache })))
    }

    pub fn urls(&self) -> &dyn UrlSigner {
        self.signer.as_ref()
    }

    pub fn store(&self) -> &dyn Storage {
        self.storage.as_ref()
    }
}
