//! `GET /api/openapi.json`. One table row per operation; the schemas come from the
//! `api-types` DTOs (`ToSchema` behind their `openapi` feature), so request and response
//! shapes cannot drift from what the handlers use. A test checks that every routed path
//! has a row.

use std::sync::LazyLock;

use api_types::*;
use axum::http::header;
use axum::response::IntoResponse;
use axum::routing::get;
use axum::Router;
use utoipa::openapi::path::{OperationBuilder, ParameterBuilder, ParameterIn};
use utoipa::openapi::request_body::RequestBodyBuilder;
use utoipa::openapi::schema::{ArrayBuilder, ComponentsBuilder, ObjectBuilder, Type};
use utoipa::openapi::security::{HttpAuthScheme, HttpBuilder, SecurityRequirement, SecurityScheme};
use utoipa::openapi::{
    Content, HttpMethod, InfoBuilder, OpenApi, OpenApiBuilder, PathItem, PathsBuilder, Ref, RefOr, Required, ResponseBuilder,
    ResponsesBuilder, Schema,
};

use crate::state::AppState;

#[derive(Clone, Copy)]
enum Body {
    None,
    One(&'static str),
    List(&'static str),
    Page(&'static str),
    Binary(&'static str),
}

#[derive(Clone, Copy)]
enum Auth {
    Public,
    User,
    Admin,
}

struct Op {
    method: HttpMethod,
    path: &'static str,
    tag: &'static str,
    summary: &'static str,
    auth: Auth,
    query: &'static [&'static str],
    req: Body,
    res: Body,
}

const PAGE: &[&str] = &["cursor", "limit"];

macro_rules! op {
    ($m:ident $path:literal, $tag:literal, $auth:ident, $summary:literal, q: $q:expr, req: $req:expr, res: $res:expr) => {
        Op { method: HttpMethod::$m, path: $path, tag: $tag, summary: $summary, auth: Auth::$auth, query: $q, req: $req, res: $res }
    };
}

use Body::{Binary, List, None as Nothing, One, Page as Paged};

#[rustfmt::skip]
const OPS: &[Op] = &[
    op!(Get "/auth/config", "auth", Public, "Mode pendaftaran dan login", q: &[], req: Nothing, res: One("AuthConfig")),
    op!(Post "/auth/invites/check", "auth", Public, "Cek kode undangan", q: &[], req: One("InviteCheck"), res: One("Ok")),
    op!(Post "/auth/register", "auth", Public, "Daftar akun; set cookie refresh", q: &[], req: One("RegisterRequest"), res: One("AuthResponse")),
    op!(Post "/auth/login", "auth", Public, "Masuk; set cookie refresh", q: &[], req: One("LoginRequest"), res: One("AuthResponse")),
    op!(Post "/auth/refresh", "auth", Public, "Tukar cookie refresh dengan access token baru", q: &[], req: Nothing, res: One("AuthResponse")),
    op!(Post "/auth/logout", "auth", Public, "Keluar; hapus cookie refresh", q: &[], req: Nothing, res: Nothing),
    op!(Post "/auth/forgot-password", "auth", Public, "Kirim link reset password", q: &[], req: One("ForgotPasswordRequest"), res: One("Ok")),
    op!(Post "/auth/reset-password", "auth", Public, "Set password baru dari link reset", q: &[], req: One("ResetPasswordRequest"), res: One("Ok")),
    op!(Post "/auth/password", "auth", User, "Ganti password", q: &[], req: One("ChangePasswordRequest"), res: One("Ok")),

    op!(Get "/me", "me", User, "Profil sendiri", q: &[], req: Nothing, res: One("Me")),
    op!(Patch "/me", "me", User, "Ubah profil", q: &[], req: One("UpdateMeRequest"), res: One("Me")),
    op!(Put "/me/avatar", "me", User, "Ganti foto profil (gambar mentah)", q: &[], req: Binary("image/*"), res: One("Me")),
    op!(Delete "/me/avatar", "me", User, "Hapus foto profil", q: &[], req: Nothing, res: One("Me")),
    op!(Get "/me/settings", "me", User, "Pengaturan", q: &[], req: Nothing, res: One("Settings")),
    op!(Patch "/me/settings", "me", User, "Ubah pengaturan", q: &[], req: One("UpdateSettingsRequest"), res: One("Settings")),
    op!(Get "/onboarding/artists", "me", User, "Artis untuk dipilih saat onboarding", q: &[], req: Nothing, res: List("ArtistSummary")),
    op!(Put "/me/taste", "me", User, "Simpan selera onboarding", q: &[], req: One("TasteRequest"), res: One("Me")),
    op!(Post "/me/onboarded", "me", User, "Lewati onboarding", q: &[], req: Nothing, res: One("Me")),

    op!(Get "/users/{username}", "users", User, "Profil pengguna", q: &[], req: Nothing, res: One("UserProfile")),
    op!(Put "/users/{username}/follow", "users", User, "Ikuti pengguna", q: &[], req: Nothing, res: One("Ok")),
    op!(Delete "/users/{username}/follow", "users", User, "Berhenti mengikuti pengguna", q: &[], req: Nothing, res: One("Ok")),
    op!(Get "/users/{username}/followers", "users", User, "Pengikut", q: &[], req: Nothing, res: List("UserRef")),
    op!(Get "/users/{username}/following", "users", User, "Yang diikuti", q: &[], req: Nothing, res: List("UserRef")),

    op!(Post "/admin/invites", "admin", Admin, "Buat undangan", q: &[], req: One("CreateInviteRequest"), res: One("Invite")),
    op!(Get "/admin/invites", "admin", Admin, "Daftar undangan", q: &[], req: Nothing, res: List("Invite")),
    op!(Delete "/admin/invites/{id}", "admin", Admin, "Hapus undangan", q: &[], req: Nothing, res: One("Ok")),
    op!(Patch "/admin/tracks/{id}/hidden", "admin", Admin, "Sembunyikan atau tampilkan lagu", q: &[], req: One("HideTrackRequest"), res: One("Ok")),
    op!(Get "/admin/users", "admin", Admin, "Daftar pengguna", q: &[], req: Nothing, res: List("AdminUser")),
    op!(Patch "/admin/users/{id}/active", "admin", Admin, "Aktifkan atau nonaktifkan akun", q: &[], req: One("SetUserActiveRequest"), res: One("Ok")),
    op!(Post "/admin/categories", "admin", Admin, "Buat kategori", q: &[], req: One("CategoryInput"), res: One("Category")),
    op!(Patch "/admin/categories/{slug}", "admin", Admin, "Ubah kategori", q: &[], req: One("CategoryInput"), res: One("Category")),
    op!(Delete "/admin/categories/{slug}", "admin", Admin, "Hapus kategori", q: &[], req: Nothing, res: One("Ok")),

    op!(Get "/tracks", "tracks", User, "Daftar lagu", q: &["cursor", "limit", "category"], req: Nothing, res: Paged("TrackSummary")),
    op!(Get "/tracks/{id}", "tracks", User, "Detail lagu", q: &[], req: Nothing, res: One("TrackDetail")),
    op!(Patch "/tracks/{id}", "tracks", User, "Ubah metadata lagu (pemilik)", q: &[], req: One("TrackMetadataInput"), res: One("TrackDetail")),
    op!(Delete "/tracks/{id}", "tracks", User, "Hapus lagu (pemilik atau admin)", q: &[], req: Nothing, res: One("Ok")),
    op!(Get "/tracks/{id}/playback", "tracks", User, "URL audio bertanda tangan", q: &[], req: Nothing, res: One("Playback")),
    op!(Get "/tracks/{id}/lyrics", "tracks", User, "Lirik", q: &[], req: Nothing, res: One("Lyrics")),
    op!(Get "/tracks/{id}/waveform", "tracks", User, "Gelombang suara", q: &[], req: Nothing, res: One("Waveform")),
    op!(Put "/tracks/{id}/cover", "tracks", User, "Ganti cover lagu (gambar mentah)", q: &[], req: Binary("image/*"), res: One("TrackDetail")),

    op!(Get "/albums/{id}", "catalog", User, "Detail album", q: &[], req: Nothing, res: One("Album")),
    op!(Get "/artists/{id}", "catalog", User, "Detail artis", q: &[], req: Nothing, res: One("Artist")),
    op!(Get "/artists/{id}/tracks", "catalog", User, "Lagu artis", q: PAGE, req: Nothing, res: Paged("TrackSummary")),
    op!(Put "/artists/{id}/image", "catalog", User, "Ganti foto artis (gambar mentah)", q: &[], req: Binary("image/*"), res: One("Ok")),
    op!(Delete "/artists/{id}/image", "catalog", User, "Hapus foto artis", q: &[], req: Nothing, res: One("Ok")),
    op!(Put "/artists/{id}/featured", "catalog", User, "Atur Pilihan artis (album)", q: &[], req: One("SetFeaturedAlbumRequest"), res: One("Ok")),
    op!(Put "/me/follows/artists/{id}", "catalog", User, "Ikuti artis", q: &[], req: Nothing, res: One("Ok")),
    op!(Delete "/me/follows/artists/{id}", "catalog", User, "Berhenti mengikuti artis", q: &[], req: Nothing, res: One("Ok")),
    op!(Get "/categories", "catalog", User, "Daftar kategori", q: &[], req: Nothing, res: List("Category")),
    op!(Get "/categories/{slug}/tracks", "catalog", User, "Halaman kategori", q: PAGE, req: Nothing, res: One("CategoryPage")),

    op!(Post "/playlists", "playlists", User, "Buat playlist", q: &[], req: One("CreatePlaylistRequest"), res: One("Playlist")),
    op!(Get "/playlists/{id}", "playlists", User, "Detail playlist", q: &[], req: Nothing, res: One("Playlist")),
    op!(Patch "/playlists/{id}", "playlists", User, "Ubah playlist (pemilik)", q: &[], req: One("UpdatePlaylistRequest"), res: One("Playlist")),
    op!(Delete "/playlists/{id}", "playlists", User, "Hapus playlist (pemilik)", q: &[], req: Nothing, res: One("Ok")),
    op!(Put "/playlists/{id}/cover", "playlists", User, "Ganti cover playlist (gambar mentah)", q: &[], req: Binary("image/*"), res: One("Playlist")),
    op!(Post "/playlists/{id}/tracks", "playlists", User, "Tambah lagu ke playlist", q: &[], req: One("PlaylistTracksRequest"), res: One("AddTracksResponse")),
    op!(Delete "/playlists/{id}/tracks", "playlists", User, "Keluarkan lagu dari playlist", q: &[], req: One("PlaylistTracksRequest"), res: One("Playlist")),
    op!(Patch "/playlists/{id}/tracks/reorder", "playlists", User, "Pindahkan satu lagu", q: &[], req: One("ReorderRequest"), res: One("Playlist")),

    op!(Get "/me/likes", "library", User, "Lagu yang disukai", q: PAGE, req: Nothing, res: Paged("TrackSummary")),
    op!(Put "/me/likes/{track_id}", "library", User, "Sukai lagu", q: &[], req: Nothing, res: One("Ok")),
    op!(Delete "/me/likes/{track_id}", "library", User, "Batal suka", q: &[], req: Nothing, res: One("Ok")),
    op!(Get "/me/library", "library", User, "Koleksi", q: &["filter", "sort", "q"], req: Nothing, res: One("Library")),
    op!(Put "/me/library/{kind}/{id}", "library", User, "Simpan ke koleksi", q: &[], req: Nothing, res: One("Ok")),
    op!(Delete "/me/library/{kind}/{id}", "library", User, "Keluarkan dari koleksi", q: &[], req: Nothing, res: One("Ok")),

    op!(Get "/search", "search", User, "Cari", q: &["q", "kind", "cursor"], req: Nothing, res: One("SearchResults")),
    op!(Get "/me/recent-searches", "search", User, "Pencarian terakhir", q: &[], req: Nothing, res: List("RecentSearch")),
    op!(Post "/me/recent-searches", "search", User, "Catat pencarian", q: &[], req: One("RecentSearchInput"), res: One("RecentSearch")),
    op!(Delete "/me/recent-searches", "search", User, "Hapus semua pencarian terakhir", q: &[], req: Nothing, res: One("Ok")),
    op!(Delete "/me/recent-searches/{id}", "search", User, "Hapus satu pencarian terakhir", q: &[], req: Nothing, res: One("Ok")),

    op!(Get "/home", "discovery", User, "Beranda", q: &[], req: Nothing, res: One("Home")),
    op!(Get "/charts/top", "discovery", User, "Tangga lagu", q: &["limit"], req: Nothing, res: List("ChartEntry")),
    op!(Get "/me/recommendations", "discovery", User, "Rekomendasi", q: &["limit", "seed"], req: Nothing, res: List("TrackSummary")),

    op!(Post "/events", "player", User, "Kirim event putar", q: &[], req: One("EventBatch"), res: One("Ok")),
    op!(Get "/me/history", "player", User, "Riwayat putar", q: PAGE, req: Nothing, res: Paged("HistoryEntry")),
    op!(Get "/me/queue", "player", User, "Antrean tersimpan", q: &[], req: Nothing, res: One("PlayerStateResponse")),
    op!(Put "/me/queue", "player", User, "Simpan antrean", q: &[], req: One("PlayerStateDto"), res: One("PlayerStateResponse")),

    op!(Post "/uploads", "uploads", User, "Mulai upload", q: &[], req: One("CreateUploadRequest"), res: One("UploadSession")),
    op!(Get "/uploads/{id}", "uploads", User, "Status upload", q: &[], req: Nothing, res: One("UploadStatus")),
    op!(Delete "/uploads/{id}", "uploads", User, "Batalkan upload", q: &[], req: Nothing, res: One("Ok")),
    op!(Put "/uploads/{id}/file", "uploads", User, "Kirim file audio (byte mentah)", q: &[], req: Binary("audio/*"), res: One("UploadStatus")),
    op!(Put "/uploads/{id}/cover", "uploads", User, "Kirim cover (gambar mentah)", q: &[], req: Binary("image/*"), res: One("UploadStatus")),
    op!(Post "/uploads/{id}/complete", "uploads", User, "Simpan metadata dan mulai proses", q: &[], req: One("TrackMetadataInput"), res: One("UploadStatus")),
    op!(Post "/uploads/{id}/retry", "uploads", User, "Proses ulang upload yang gagal", q: &[], req: Nothing, res: One("UploadStatus")),
    op!(Get "/me/uploads", "uploads", User, "Upload saya", q: PAGE, req: Nothing, res: Paged("UploadStatus")),

    op!(Get "/media/{key}", "media", Public, "File media lewat URL bertanda tangan", q: &["exp", "sig"], req: Nothing, res: Binary("application/octet-stream")),
    op!(Get "/healthz", "health", Public, "Cek kesehatan", q: &[], req: Nothing, res: One("Health")),
];

/// Paths mounted outside `API_PREFIX`.
fn full_path(path: &str) -> String {
    if path.starts_with("/media/") || path == "/healthz" { path.to_string() } else { format!("{API_PREFIX}{path}") }
}

fn reference(name: &str) -> RefOr<Schema> {
    RefOr::Ref(Ref::from_schema_name(name))
}

fn schema(body: Body) -> Option<(&'static str, RefOr<Schema>)> {
    let json = "application/json";
    match body {
        Body::None => None,
        Body::One(name) => Some((json, reference(name))),
        Body::List(name) => Some((json, ArrayBuilder::new().items(reference(name)).build().into())),
        Body::Page(name) => Some((
            json,
            ObjectBuilder::new()
                .property("items", ArrayBuilder::new().items(reference(name)))
                .required("items")
                .property("next_cursor", ObjectBuilder::new().schema_type(Type::String))
                .build()
                .into(),
        )),
        Body::Binary(mime) => Some((mime, ObjectBuilder::new().schema_type(Type::String).format(Some(utoipa::openapi::SchemaFormat::KnownFormat(utoipa::openapi::KnownFormat::Binary))).build().into())),
    }
}

fn operation(op: &Op) -> utoipa::openapi::path::Operation {
    let mut b = OperationBuilder::new().tag(op.tag).summary(Some(op.summary));
    for name in op.path.split('/').filter_map(|s| s.strip_prefix('{')?.strip_suffix('}')) {
        b = b.parameter(
            ParameterBuilder::new()
                .name(name)
                .parameter_in(ParameterIn::Path)
                .required(Required::True)
                .schema(Some(ObjectBuilder::new().schema_type(Type::String))),
        );
    }
    for name in op.query {
        b = b.parameter(
            ParameterBuilder::new()
                .name(*name)
                .parameter_in(ParameterIn::Query)
                .required(if *name == "q" && op.path == "/search" { Required::True } else { Required::False })
                .schema(Some(ObjectBuilder::new().schema_type(Type::String))),
        );
    }
    if let Some((mime, s)) = schema(op.req) {
        b = b.request_body(Some(RequestBodyBuilder::new().content(mime, Content::new(Some(s))).required(Some(Required::True)).build()));
    }
    let ok = match schema(op.res) {
        Some((mime, s)) => ResponseBuilder::new().description("OK").content(mime, Content::new(Some(s))),
        None => ResponseBuilder::new().description("OK, tanpa isi"),
    };
    let error = || ResponseBuilder::new().description("Galat").content("application/json", Content::new(Some(reference("ErrorBody"))));
    let mut responses = ResponsesBuilder::new().response("200", ok).response("4XX", error());
    match op.auth {
        Auth::Public => {}
        Auth::User | Auth::Admin => {
            b = b.security(SecurityRequirement::new("bearer", Vec::<String>::new()));
            responses = responses.response("401", error());
        }
    }
    if matches!(op.auth, Auth::Admin) {
        b = b.description(Some("Khusus admin."));
        responses = responses.response("403", error());
    }
    b.responses(responses).build()
}

fn components() -> utoipa::openapi::Components {
    macro_rules! schemas {
        ($($t:ty),* $(,)?) => {{
            // `schema_from` registers only the type itself; `schemas` adds the types it refers to.
            let mut nested = Vec::new();
            $(<$t as utoipa::ToSchema>::schemas(&mut nested);)*
            ComponentsBuilder::new().schemas_from_iter(nested)$(.schema_from::<$t>())*
        }};
    }
    schemas!(
        AuthConfig, RegisterRequest, LoginRequest, AuthResponse, ForgotPasswordRequest, ResetPasswordRequest,
        ChangePasswordRequest, Ok, Me, UpdateMeRequest, Settings, UpdateSettingsRequest, ArtistSummary, TasteRequest,
        UserProfile, UserRef, CreateInviteRequest, Invite, HideTrackRequest, AdminUser, SetUserActiveRequest, SetFeaturedAlbumRequest, CategoryInput,
        Category, TrackSummary, TrackDetail, TrackMetadataInput, Playback, Lyrics, Waveform, Album, Artist, CategoryPage,
        CreatePlaylistRequest, Playlist, UpdatePlaylistRequest, PlaylistTracksRequest, AddTracksResponse, ReorderRequest,
        Library, SearchResults, RecentSearch, RecentSearchInput, Home, ChartEntry, EventBatch, HistoryEntry,
        PlayerStateResponse, PlayerStateDto, CreateUploadRequest, UploadSession, UploadStatus, Health, ErrorBody,
    )
    // The invite check body lives in the route module, not in api-types.
    .schema("InviteCheck", ObjectBuilder::new().property("code", ObjectBuilder::new().schema_type(Type::String)).required("code"))
    .security_scheme("bearer", SecurityScheme::Http(HttpBuilder::new().scheme(HttpAuthScheme::Bearer).bearer_format("JWT").build()))
    .build()
}

pub fn document() -> OpenApi {
    let mut paths = PathsBuilder::new();
    for op in OPS {
        paths = paths.path(full_path(op.path), PathItem::new(op.method.clone(), operation(op)));
    }
    OpenApiBuilder::new()
        .info(
            InfoBuilder::new()
                .title("Nada API")
                .version(env!("CARGO_PKG_VERSION"))
                .description(Some("Akses lewat bearer token dari /auth/login atau /auth/refresh. Tulis butuh header x-requested-with: nada.")),
        )
        .paths(paths.build())
        .components(Some(components()))
        .build()
}

static JSON: LazyLock<String> = LazyLock::new(|| document().to_pretty_json().expect("openapi serialises"));

async fn serve() -> impl IntoResponse {
    ([(header::CONTENT_TYPE, "application/json")], JSON.as_str())
}

/// Scalar renders the spec above. Version pinned; the page carries its own CSP so the
/// app-wide one (`script-src 'self'`) stays strict everywhere else.
const DOCS_HTML: &str = r#"<!doctype html>
<html lang="id">
<head>
  <meta charset="utf-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1" />
  <title>Nada API</title>
</head>
<body>
  <div id="app"></div>
  <script type="module">
    import { createApiReference } from 'https://cdn.jsdelivr.net/npm/@scalar/api-reference@1.88.0/esm.js'
    createApiReference('#app', {
      url: '/api/openapi.json',
      withDefaultFonts: false,
      showDeveloperTools: 'never',
      agent: { disabled: true },
      authentication: { preferredSecurityScheme: 'bearer' },
      onBeforeRequest: ({ requestBuilder }) => {
        requestBuilder.headers.set('x-requested-with', 'nada')
      },
    })
  </script>
</body>
</html>"#;

const DOCS_CSP: &str = "default-src 'self'; script-src 'self' 'unsafe-inline' https://cdn.jsdelivr.net; \
     style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; font-src 'self' data:; connect-src 'self'; \
     worker-src 'self' blob:; frame-ancestors 'none'";

async fn docs() -> impl IntoResponse {
    ([(header::CONTENT_TYPE, "text/html; charset=utf-8"), (header::CONTENT_SECURITY_POLICY, DOCS_CSP)], DOCS_HTML)
}

pub fn router() -> Router<AppState> {
    Router::new().route("/api/openapi.json", get(serve)).route("/api/docs", get(docs))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Paths as the route modules spell them, read from their source.
    fn routed_paths() -> Vec<String> {
        let sources = [
            include_str!("routes/admin.rs"), include_str!("routes/auth.rs"), include_str!("routes/catalog.rs"),
            include_str!("routes/events.rs"), include_str!("routes/health.rs"), include_str!("routes/home.rs"),
            include_str!("routes/library.rs"), include_str!("routes/me.rs"), include_str!("routes/media.rs"),
            include_str!("routes/player.rs"), include_str!("routes/playlists.rs"), include_str!("routes/search.rs"),
            include_str!("routes/tracks.rs"), include_str!("routes/uploads.rs"), include_str!("routes/users.rs"),
        ];
        let mut out = Vec::new();
        for src in sources {
            for chunk in src.split(".route(").skip(1) {
                let path = chunk.trim_start().trim_start_matches('"').split('"').next().unwrap_or_default();
                out.push(path.replace("{*key}", "{key}"));
            }
        }
        out
    }

    #[test]
    fn every_routed_path_is_documented() {
        let documented: std::collections::HashSet<&str> = OPS.iter().map(|o| o.path).collect();
        let routed = routed_paths();
        assert!(routed.len() > 50, "found the routes: {}", routed.len());
        let missing: Vec<&String> = routed.iter().filter(|p| !documented.contains(p.as_str())).collect();
        assert!(missing.is_empty(), "undocumented routes: {missing:?}");
        let extra: Vec<&&str> = documented.iter().filter(|p| !routed.iter().any(|r| r == **p)).collect();
        assert!(extra.is_empty(), "documented but not routed: {extra:?}");
    }

    #[test]
    fn every_reference_resolves() {
        let json = serde_json::to_value(document()).unwrap();
        let text = json.to_string();
        let schemas = json["components"]["schemas"].as_object().unwrap();
        for part in text.split("\"#/components/schemas/").skip(1) {
            let name = part.split('"').next().unwrap();
            assert!(schemas.contains_key(name), "missing schema {name}");
        }
        assert!(json["paths"]["/api/v1/tracks/{id}"]["get"]["security"].is_array());
        assert!(json["paths"]["/api/v1/auth/login"]["post"]["security"].is_null());
    }
}
