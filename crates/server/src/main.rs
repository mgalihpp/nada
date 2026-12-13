//! `cargo run -p server` serves the API. Subcommands:
//! `create-admin <email> <username>` (password from NADA_ADMIN_PASSWORD or stdin) and
//! `create-invite [days]`.
#![forbid(unsafe_code)]

use std::io::BufRead;
use std::net::SocketAddr;

use anyhow::{bail, Context};
use api_types::{Role, UserId};
use server::auth::{password, tokens};
use server::{AppState, Config};
use time::OffsetDateTime;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // .env wins over the DATABASE_URL that .cargo/config.toml injects for tests; deployments ship no .env.
    dotenvy::dotenv_override().ok();
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| "info,sqlx=warn,tower_http=info".into()))
        .init();

    let config = Config::from_env()?;
    let args: Vec<String> = std::env::args().skip(1).collect();
    let db = nada_db::connect(&config.database_url, 10).await.context("tidak bisa terhubung ke PostgreSQL (DATABASE_URL)")?;

    match args.first().map(String::as_str) {
        Some("create-admin") => create_admin(&db, &args[1..]).await,
        Some("create-invite") => create_invite(&db, args.get(1)).await,
        None | Some("serve") => serve(config, db).await,
        Some(other) => bail!("perintah tidak dikenal: {other}. Pakai serve, create-admin, atau create-invite"),
    }
}

async fn serve(config: Config, db: nada_db::PgPool) -> anyhow::Result<()> {
    if config.worker_enabled && !nada_media::tools_available(&config.ffmpeg, &config.ffprobe).await {
        bail!(
            "ffmpeg dan ffprobe tidak ditemukan ({} / {}). Pasang ffmpeg atau isi FFMPEG_PATH dan FFPROBE_PATH.",
            config.ffmpeg,
            config.ffprobe
        );
    }
    let addr = config.bind_addr;
    let state = AppState::new(config, db)?;
    tokio::spawn(server::colors::backfill(state.clone()));
    if state.config.worker_enabled {
        nada_worker::spawn(nada_worker::WorkerConfig {
            db: state.db.clone(),
            storage: state.storage.clone(),
            ffmpeg: state.config.ffmpeg.clone(),
            ffprobe: state.config.ffprobe.clone(),
            concurrency: state.config.worker_concurrency,
        });
    }
    let app = server::app(state);
    let listener = tokio::net::TcpListener::bind(addr).await.with_context(|| format!("tidak bisa bind {addr}"))?;
    tracing::info!(%addr, "Nada API siap");
    axum::serve(listener, app.into_make_service_with_connect_info::<SocketAddr>())
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await?;
    Ok(())
}

async fn create_admin(db: &nada_db::PgPool, args: &[String]) -> anyhow::Result<()> {
    let [email, username] = args else { bail!("pakai: create-admin <email> <username>") };
    let pw = match std::env::var("NADA_ADMIN_PASSWORD") {
        Ok(p) => p,
        Err(_) => {
            eprintln!("Kata sandi admin (min. 8 karakter), lalu Enter:");
            std::io::stdin().lock().lines().next().context("kata sandi kosong")??
        }
    };
    if let Some(e) = api_types::validate::password(&pw).or(api_types::validate::username(username)).or(api_types::validate::email(email)) {
        bail!("{}: {}", e.field, e.message);
    }
    let hash = password::hash(pw).await.map_err(|e| anyhow::anyhow!("{e}"))?;
    let mut tx = db.begin().await?;
    let user = nada_db::auth::create_user(
        &mut tx,
        nada_db::auth::NewUser { email, username, display_name: username, password_hash: &hash, role: Role::Admin },
    )
    .await
    .map_err(|e| anyhow::anyhow!("{e}"))?;
    tx.commit().await?;
    println!("Admin dibuat: {} ({})", user.username, user.id);
    Ok(())
}

async fn create_invite(db: &nada_db::PgPool, days: Option<&String>) -> anyhow::Result<()> {
    let days: i64 = days.map(|d| d.parse()).transpose().context("jumlah hari harus angka")?.unwrap_or(7);
    let code = tokens::invite_code();
    let expires = OffsetDateTime::now_utc() + time::Duration::days(days);
    nada_db::auth::insert_invite(db, &tokens::sha256_hex(&code), None::<UserId>, expires)
        .await
        .map_err(|e| anyhow::anyhow!("{e}"))?;
    println!("Kode undangan (berlaku {days} hari): {code}");
    Ok(())
}
