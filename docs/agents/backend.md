# Backend brief for parallel builders

Read first: `docs/PRD.md`, `docs/SDD.md` (endpoint tables in "Daftar endpoint API v1", streaming/upload, search, auth). The wire contract is `crates/api-types/src/dto.rs` + `enums.rs`. Use those types exactly. If a field is genuinely missing, add it to api-types (additive only, keep `#[serde(default)]` for new request fields) and say so in your report.

## Layout and conventions (already in place, follow them)

- `crates/server/src/routes/<module>.rs`: thin axum handlers. Each module exposes `pub fn router() -> Router<AppState>` and is already merged in `routes/mod.rs` under `/api/v1` (media and health are mounted at root). Do not edit `routes/mod.rs`.
- `crates/db/src/<module>.rs`: sqlx queries as plain `pub async fn`s taking `&PgPool` (or `&mut PgConnection` in a transaction). Runtime queries (`sqlx::query_as::<_, Row>`), not the `query!` macros. SQL assembled with `format!` from `'static` fragments must be wrapped with `crate::fragments(...)` (sqlx 0.9 rejects dynamic strings otherwise). User input is ALWAYS a bind parameter.
- Track listings MUST use `nada_db::rows::TRACK_SELECT` (+ `WHERE` with `rows::TRACK_LISTED` for listings) and map with `TrackRow::to_summary(state.urls())`. In those queries `$1` is always the viewer's user id.
- `crates/core/src/<module>.rs`: pure domain logic with unit tests (position math, ranking, policy decisions). Ownership checks use `nada_core::policy::{require_owner_or_admin, can_view, is_listed_for, Actor}`. Every write handler takes `user: AuthUser` (`crate::auth::AuthUser`) and checks ownership in a core policy call before mutating.
- Errors: return `ApiResult<Json<T>>`; use `nada_core::AppError` variants (`NotFound("Lagu")`, `Forbidden(..)`, `field(..)`, `check(validate::collect([...]))`). sqlx errors convert with `?` via `nada_db::db_err` / `From<sqlx::Error> for ApiError`.
- Pagination: cursor helpers in `nada_core::cursor` (`limit`, `encode_time`/`decode_time`, `encode_offset`/`decode_offset`, `split_page` with `limit + 1` rows). Response `Page<T>`.
- Media URLs: `state.urls()` (`UrlSigner`): `audio_url(key)` (10 min) and `image_url`/`cover(prefix, color)`/`avatar(prefix)`. Storage: `state.store()` (`Storage` trait). Keys come from `nada_core::media` helpers, never from filenames.
- Privacy: listings (search, home, charts, category, artist, album, profile) only show `public AND NOT hidden` items plus the viewer's own. Direct access by id: public/unlisted for everyone, private only owner/admin (`can_view`). Filter in SQL, not after.
- Visibility to `public` requires `rights_confirmed = true` (422 otherwise).
- Indonesian, casual, user-facing error messages (match existing ones in `routes/auth.rs`).
- `#![forbid(unsafe_code)]` everywhere. No `unwrap()` on request data. No new comments narrating code; keep only non-obvious "why" comments.

## Tests (required)

- Integration tests in `crates/server/tests/<your_module>.rs` using `mod common; use common::TestApp;` and `#[sqlx::test(migrator = "nada_db::MIGRATOR")]` (fresh DB per test; Postgres runs at localhost:5433, user `nada`, trust auth; `.cargo/config.toml` sets DATABASE_URL). See `crates/server/tests/auth.rs` for style. `TestApp::register(username)` returns `(token, Me)`; `make_admin(&me)`.
- Every endpoint: one success test and at least one failure (401 without token, 403 non-owner, 404, or 422).
- Seed tracks directly in SQL when you need ready tracks (insert artist + track with `status='ready'`), unless you own the upload pipeline.
- Run `cargo test -p server --test <file>` and `cargo test -p nada-core` before reporting. Also `cargo clippy -p server --tests -- -D warnings` for your files.
- The shared cargo `target/` is locked while another agent builds; waiting on "Blocking waiting for file lock" is normal.

## Do not touch

Files owned by other builders, `routes/mod.rs`, `routes/auth.rs`, `server/src/{lib,main,config,state,error}.rs`, `auth/*`, `Cargo.toml` files of crates you do not own, and `crates/db/migrations/*`. The schema in `0001_init.sql` already covers MVP and Rilis 2; if you truly need a schema change, stop and report it instead of editing migrations. Commit nothing; the coordinator commits.
