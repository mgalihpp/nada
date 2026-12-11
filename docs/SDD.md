
# SDD Nada (versi Rust)
2026-12-11 · Stunob
## Ringkasan arsitektur
Nada jalan sebagai satu binary Rust plus PostgreSQL. Browser bicara ke API lewat JSON dan memutar audio langsung dari URL media bertanda tangan, sementara worker di proses yang sama mengolah upload di belakang. Polanya meniru layanan streaming besar (API katalog terpisah dari jalur media, upload diproses lewat antrean), tapi diperkecil supaya muat di satu laptop atau satu VPS.
API nggak pernah mengirim isi audio. Ia cuma memberi URL bertanda tangan, lalu handler media yang melayani file dengan Range supaya seek cepat.
|
Komponen |
Tugas |
Teknologi |
|
Frontend |
Layar, player, antrean, gestur, PWA |
Dioxus (web, WASM), dioxus-router, signals, web-sys |
|
Tipe bersama |
Struct request dan respons yang dipakai server dan frontend |
crate api-types (serde) |
|
API |
Auth, katalog, playlist, upload, pencarian |
Axum, tower-http, sqlx, jsonwebtoken, argon2 |
|
Handler media |
Cek tanda tangan, kirim file dengan Range |
tower-http ServeFile, hmac + sha2 |
|
Worker |
Baca tag, ambil sampul, transcode, isi metadata |
tokio task, lofty, image, ffmpeg |
|
Database |
Data, pencarian, antrean job |
PostgreSQL 16, pg_trgm, unaccent |
|
Media |
File asli, hasil transcode, sampul |
Folder lokal lewat trait Storage |
|
Reverse proxy |
HTTPS dan file statis, hanya di VPS |
Caddy |
## Pilihan stack
Semua crate di bawah dipilih karena matang, aktif, dan punya banyak contoh. Versi dikunci di 
```
Cargo.lock; cek versi terbaru saat 
```
cargo add, karena beberapa crate (misalnya argon2, jsonwebtoken, dan Dioxus) sedang ganti versi mayor.
|
Kebutuhan |
Pilihan |
Kenapa |
|
Runtime async |
tokio |
Standar de facto, dipakai Axum dan sqlx |
|
Web framework |
Axum |
Dari tim tokio, routing tanpa macro, extractor bertipe, middleware dari ekosistem tower. Path parameter pakai sintaks 
```
/{id} |
|
Middleware HTTP |
tower-http |
CORS, trace, kompresi, request id, timeout, dan ServeFile yang sudah mendukung HTTP Range (206 dan 416) |
|
Database |
PostgreSQL 16 |
Relasi kuat, full-text search dan pg_trgm bawaan, SKIP LOCKED untuk antrean job, jadi nggak perlu Redis |
|
Akses database |
sqlx |
Query SQL biasa yang dicek saat kompilasi (
```
query!, 
```
query_as!), migrasi tertanam lewat 
```
sqlx::migrate!, mode offline (
```
cargo sqlx prepare) supaya CI nggak butuh database |
|
Auth token |
jsonwebtoken |
Encode dan decode JWT HS256 dengan Validation untuk cek exp |
|
Hash password |
argon2 (RustCrypto) |
Argon2id dengan parameter default yang direkomendasikan, format PHC |
|
Cookie |
axum-extra (CookieJar) |
Set cookie refresh httpOnly, Secure, SameSite |
|
Tanda tangan URL media |
hmac + sha2 |
HMAC-SHA256 dari key dan waktu kedaluwarsa |
|
Rate limit |
tower_governor |
Rate limit per IP di memori, tanpa Redis; pakai 
```
into_make_service_with_connect_info |
|
Cache kecil |
moka |
Cache hasil cari dan rak beranda di memori |
|
Metadata audio |
lofty |
Baca judul, artis, album, nomor lagu, durasi dari MP3, M4A, FLAC, WAV, OGG |
|
Transcode dan waveform |
ffmpeg + ffprobe lewat 
```
tokio::process::Command |
Paling andal untuk AAC dan loudness normalization; Rust cukup mengatur proses dan membaca hasilnya |
|
Gambar sampul |
image |
Ubah ukuran dan encode ulang, sekaligus membuang EXIF |
|
Validasi input |
validator + serde |
Aturan panjang, email, dan format di struct request |
|
Error |
thiserror |
Satu enum AppError yang dipetakan ke status HTTP |
|
Konfigurasi |
dotenvy + struct config bertipe |
Server gagal start dengan pesan jelas kalau variabel wajib kosong |
|
Log |
tracing + tracing-subscriber |
Log terstruktur dengan request id |
|
Tipe bersama |
crate api-types (serde) |
Struct request dan respons dipakai server dan frontend, jadi beda kontrak ketahuan saat kompilasi. Crate ini nggak boleh bergantung ke tokio atau sqlx supaya bisa jalan di WASM |
|
Dokumentasi API |
utoipa |
OpenAPI dari kode Rust untuk dokumentasi dan tes manual; frontend nggak butuh generate tipe lagi |
|
ID |
uuid (fitur v7) |
ID urut waktu, aman dipakai di URL |
|
Frontend |
Dioxus (web) + dioxus-router |
Lihat bagian Frontend di bawah |
|
API browser |
web-sys + wasm-bindgen |
Elemen audio, Media Session, localStorage, upload dengan progres |
|
Klien HTTP di frontend |
reqwest (di WASM memakai fetch browser) |
Satu klien untuk semua panggilan API, kirim cookie refresh dengan credentials |
## Frontend: Dioxus
Keputusan Stunob (11 Desember 2026): frontend pakai Dioxus, versi web dulu. Kode Rust di-compile ke WebAssembly dan jalan di browser. Backend nggak berubah dan kontraknya tetap HTTP + JSON; bedanya, tipe request dan respons sekarang dibagi lewat crate 
```
api-types.
### Kenapa Dioxus cocok di sini
- 
Satu bahasa dari database sampai layar. Tipe dari 
```
api-types dipakai langsung, nggak perlu generate TypeScript.
- 
Gaya komponennya mirip React (komponen, props, hooks, 
```
rsx!), jadi pola dari desain Nada dan Spotify Web gampang ditiru.
- 
Router bertipe dengan layout dan 
```
Outlet, pas untuk AppShell yang nggak pernah dibuat ulang.
- 
Kode yang sama nanti bisa dijalankan sebagai app desktop atau mobile (
```
dx serve --desktop), kalau dibutuhkan setelah MVP.
### Arsitektur frontend (meniru Spotify Web)
- 
AppShell: komponen layout di router (
```
#[layout(AppShell)]) berisi sidebar (desktop) atau tab bar (mobile), top bar, 
```
Outlet::<Route> untuk konten, panel kanan (antrean atau lirik), dan PlayerBar. Semua rute ada di dalam layout ini, jadi shell dan player nggak pernah dibuat ulang saat pindah halaman.
- 
Routing: enum 
```
Route dengan 
```
#[derive(Routable)]: 
```
/, 
```
/search, 
```
/genre/:slug, 
```
/library, 
```
/playlist/:id, 
```
/album/:id, 
```
/artist/:id, 
```
/upload, 
```
/user/:username, 
```
/settings. Player penuh dan lirik adalah overlay, bukan rute.
- 
State player: satu 
```
PlayerState lewat context atau 
```
GlobalSignal: queue, index, shuffle, repeat, posisi, volume, is_playing, source. Logika antrean (next, previous, shuffle, repeat) ditulis sebagai fungsi Rust biasa tanpa DOM, jadi bisa dites dengan 
```
cargo test. Posisi disimpan ke localStorage tiap beberapa detik.
- 
AudioEngine: satu elemen 
```
audio di AppShell. Saat mount, elemennya diambil lewat 
```
onmounted + 
```
as_web_event() lalu di-cast ke 
```
web_sys::HtmlAudioElement. Engine memasang listener 
```
timeupdate, 
```
ended, 
```
error, dan 
```
waiting yang mengubah signal; komponen lain cuma membaca signal dan memanggil method engine (play, pause, seek, set_src).
- 
Media Session: metadata, sampul, dan handler play, pause, next, previous, seekto lewat 
```
web_sys::MediaSession. API ini ditandai belum stabil di web-sys (perlu flag 
```
web_sys_unstable_apis saat build), jadi kalau merepotkan, pakai potongan JS kecil lewat 
```
document::eval.
- 
Data: 
```
use_resource memanggil fungsi di modul 
```
api yang mengembalikan tipe 
```
api-types. Access token disimpan di signal memori dan di-refresh otomatis saat dapat 401. Cache kecil per halaman sudah cukup untuk MVP.
- 
Prefetch: saat lagu tersisa sekitar 15 detik, URL lagu berikutnya diminta duluan.
- 
Upload: 
```
web_sys::XmlHttpRequest, supaya progres per file kelihatan dan bisa dibatalkan.
- 
Gestur: modul 
```
gesture kecil di atas pointer event (
```
onpointerdown, 
```
onpointermove, 
```
onpointerup, koordinat lewat 
```
as_web_event()): geser mini player untuk ganti lagu, tarik ke bawah untuk menutup player penuh, tekan lama untuk menu, dan tarik untuk mengurutkan playlist. Ambang jarak dan kecepatan mengikuti PRD.
- 
Hotkeys: satu listener 
```
keydown di window lewat web-sys, nonaktif saat fokus di input.
- 
Styling: CSS variables untuk token warna Nada + Tailwind.
- 
PWA: 
```
manifest.webmanifest, ikon, dan service worker kecil (file JS di 
```
public/) untuk cache shell dan file WASM.
### Kalau nanti ke desktop atau mobile
Semua akses browser (audio, Media Session, localStorage, upload XHR) dikumpulkan di modul 
```
platform di balik fitur Cargo 
```
web. Versi desktop atau mobile tinggal menambah implementasi lain di modul itu, misalnya audio lewat webview atau pemutar native, tanpa menyentuh layar.
### Risiko dan penanganannya
|
Risiko |
Penanganan |
|
Ekosistem jauh lebih kecil dari React: komponen siap pakai, drag and drop, dan gestur harus dibuat sendiri |
Spike 1 sampai 2 hari di awal tahap 1: AudioEngine, satu gestur geser, dan Media Session dicoba di HP sungguhan sebelum layar lain dibangun |
|
Ukuran WASM bikin buka pertama lambat di HP |
Profil release dengan 
```
opt-level = "z" dan 
```
lto = true, wasm-opt, kompresi brotli di Caddy, cache service worker; ukur tiap tahap terhadap target di PRD |
|
API Dioxus masih sering berubah antar versi mayor |
Kunci versi di 
```
Cargo.lock, upgrade dengan sengaja dalam satu commit |
|
Debugging WASM lebih susah dari JS |
```
tracing ke console browser, panic hook, dan logika dipisah dari DOM supaya bisa dites di native |
|
Kode perekat ke API browser lewat web-sys |
Dikumpulkan di modul 
```
platform dan AudioEngine, jadi layar nggak pernah menyentuh web-sys langsung |
## Struktur repo dan workspace
Satu repo (monorepo) dengan satu Cargo workspace untuk semuanya: backend, frontend Dioxus, dan crate tipe bersama. Crate dipecah supaya kompilasi ulang cuma menyentuh bagian yang berubah, logika bisnis bisa dites tanpa HTTP, dan frontend nggak ikut menarik tokio atau sqlx ke WASM.
```
|
Crate |
Isi |
Bergantung ke |
|
api-types |
Struct request dan respons, enum kode error, aturan validasi sederhana yang sama di dua sisi |
serde saja |
|
server |
Router, extractor auth, handler tipis yang memanggil service, OpenAPI |
api-types, core, db, storage, worker |
|
core |
Tipe domain (Track, Playlist, User), service, require_owner_or_admin, AppError |
api-types |
|
db |
Repository per tabel, query sqlx, migrasi |
core |
|
media |
Probe, transcode, waveform, sampul |
core |
|
storage |
Trait Storage (save, open, signed_url, delete) dan implementasi disk lokal |
core |
|
worker |
Ambil job dari tabel jobs, jalankan pipeline media, update status lagu |
core, db, media, storage |
|
web |
App Dioxus: rute, layar, player, gestur, klien API, modul platform |
api-types (nggak pernah ke crate backend) |
Aturan: handler di 
```
server hanya membaca request dan memanggil service. Cek izin dan logika ada di 
```
core, supaya endpoint baru nggak bisa lupa mengecek pemilik.
Supaya 
```
core nggak bergantung ke 
```
db, service memakai trait repository yang didefinisikan di 
```
core (misalnya 
```
TrackRepo), lalu 
```
db mengimplementasikannya dengan sqlx. Tes service cukup memakai implementasi palsu di memori.
Worker default jalan sebagai task tokio di dalam proses server (satu binary, paling gampang di lokal). Dengan 
```
NADA_WORKER=off di server dan 
```
cargo run -p worker, worker bisa dipisah ke proses sendiri saat di VPS.
## Skema database
Semua id UUID v7, semua tabel punya 
```
created_at dan 
```
updated_at (timestamptz). Migrasi ada di 
```
crates/db/migrations dan dijalankan otomatis saat server start lewat 
```
sqlx::migrate!. Database mulai kosong; hanya kategori yang diisi seed.
|
Tabel |
Kolom utama |
Catatan |
|
users |
id, email (unik, citext), username (unik), display_name, password_hash, role (user/admin), avatar_key, is_active |
Password hanya disimpan sebagai hash Argon2id (format PHC) |
|
refresh_tokens |
id, user_id, token_hash, family_id, expires_at, revoked_at, user_agent |
Token asli nggak pernah disimpan, hanya SHA-256-nya. family_id untuk deteksi token dicuri |
|
invites |
id, code_hash, created_by, used_by, expires_at |
Dipakai kalau pendaftaran hanya lewat undangan (keputusan terbuka) |
|
artists |
id, name, name_normalized, slug, bio, image_key, owner_user_id |
Dibuat otomatis dari metadata upload; name_normalized mencegah artis dobel |
|
albums |
id, title, artist_id, release_date, cover_key, kind (album/single/ep) |
 |
|
tracks |
id, title, artist_id, album_id, uploader_id, duration_ms, track_no, status, visibility, original_key, audio_128_key, audio_256_key, waveform (jsonb), lyrics_lrc, category_id, play_count, search_vector (tsvector), fail_reason |
status: uploading, processing, ready, failed. visibility: private (default), unlisted, public |
|
categories |
id, slug, name, color, image_key, sort_order |
Diisi seed |
|
playlists |
id, owner_id, title, description, cover_key, visibility |
Default private |
|
playlist_tracks |
playlist_id, track_id, position (numeric), added_by, added_at |
Position numeric supaya bisa sisip di tengah tanpa menggeser semua baris |
|
liked_tracks |
user_id, track_id, liked_at |
PK gabungan |
|
saved_items |
user_id, item_type (album/playlist), item_id, saved_at |
Isi Koleksi selain lagu disukai |
|
follows |
user_id, artist_id, followed_at |
Rilis 2 |
|
play_events |
id, user_id, track_id, event (start/skip/complete/error), position_ms, source, created_at |
Sumber beranda, tangga lagu, riwayat, dan metrik PRD |
|
player_states |
user_id, queue (jsonb), idx, position_ms, shuffle, repeat, device_id |
Satu baris per user, Rilis 2 |
|
recent_searches |
id, user_id, query atau item_type + item_id |
Dibatasi 20 terakhir per user |
|
user_settings |
user_id, theme, audio_quality, crossfade_sec |
 |
|
upload_sessions |
id, user_id, track_id, filename, size_bytes, mime, bytes_received, expires_at |
Sesi upload yang nggak selesai dalam 24 jam dihapus |
|
jobs |
id, kind, payload (jsonb), status, attempts, run_after, locked_at, last_error |
Antrean job pengganti Redis, diambil worker dengan 
```
FOR UPDATE SKIP LOCKED |
Indeks penting:
- 
GIN pada 
```
tracks.search_vector, plus indeks trigram (pg_trgm) pada 
```
tracks.title, 
```
artists.name, 
```
albums.title.
- 
```
tracks (visibility, status, created_at desc) untuk daftar publik terbaru.
- 
```
play_events (user_id, created_at desc) dan 
```
(track_id, created_at) untuk riwayat dan tangga lagu.
- 
```
playlist_tracks (playlist_id, position).
- 
```
jobs (status, run_after) untuk pengambilan job.
Tangga lagu dihitung ke materialized view 
```
track_stats_7d yang di-refresh tiap jam oleh worker, supaya query beranda tetap murah.
## Daftar endpoint API v1
Semua rute di bawah 
```
/api/v1, kecuali 
```
/media dan 
```
/healthz. Tanda ★ artinya wajib login, ★★ artinya pemilik data atau admin. Di Axum, path ditulis dengan sintaks 
```
{id}.
### Auth dan akun
|
Metode |
Path |
Fungsi |
|
POST |
/auth/register |
Daftar akun baru (dengan kode undangan kalau diaktifkan) |
|
POST |
/auth/login |
Masuk, kembalikan access token dan set cookie refresh |
|
POST |
/auth/refresh |
Tukar cookie refresh dengan access token baru (rotasi) |
|
POST |
/auth/logout |
Cabut refresh token, hapus cookie |
|
GET, PATCH |
/me ★ |
Profil sendiri |
|
GET, PATCH |
/me/settings ★ |
Pengaturan |
|
GET, PUT |
/me/queue ★ |
Status antrean (Rilis 2) |
|
GET |
/me/likes ★ |
Lagu disukai |
|
PUT, DELETE |
/me/likes/{track_id} ★ |
Suka atau batal suka |
|
GET |
/me/library ★ |
Koleksi dengan filter type |
|
PUT, DELETE |
/me/library/{type}/{id} ★ |
Simpan atau hapus dari koleksi |
|
GET |
/me/uploads ★ |
Upload milik sendiri beserta status |
|
GET, DELETE |
/me/recent-searches ★ |
Riwayat cari |
### Katalog dan pemutaran
|
Metode |
Path |
Fungsi |
|
GET |
/home ★ |
Rak beranda (lanjut dengar, baru, tangga lagu, kategori) |
|
GET |
/tracks ★ |
Daftar lagu yang boleh dilihat, filter dan cursor |
|
GET |
/tracks/{id} ★ |
Detail lagu |
|
PATCH, DELETE |
/tracks/{id} ★★ |
Ubah atau hapus lagu |
|
GET |
/tracks/{id}/playback ★ |
URL audio bertanda tangan, berlaku 10 menit |
|
GET |
/tracks/{id}/lyrics ★ |
Lirik LRC |
|
GET |
/tracks/{id}/waveform ★ |
Data gelombang untuk seek bar |
|
GET |
/albums/{id} ★ |
Album dan lagunya |
|
GET |
/artists/{id} ★ |
Profil artis |
|
GET |
/artists/{id}/tracks ★ |
Lagu populer artis |
|
GET |
/categories ★ |
Daftar kategori |
|
GET |
/categories/{slug}/tracks ★ |
Lagu dalam satu kategori |
|
GET |
/charts/top ★ |
Tangga lagu 7 hari |
|
GET |
/search?q=&type= ★ |
Cari lagu, artis, album, playlist, user |
|
GET |
/users/{username} ★ |
Profil pengguna |
Karena app ini pribadi, semua endpoint katalog juga wajib login. Lagu pribadi hanya kelihatan oleh pemiliknya.
### Playlist
|
Metode |
Path |
Fungsi |
|
POST |
/playlists ★ |
Buat playlist |
|
GET |
/playlists/{id} ★ |
Detail (pribadi hanya untuk pemilik) |
|
PATCH, DELETE |
/playlists/{id} ★★ |
Ubah atau hapus |
|
POST |
/playlists/{id}/tracks ★★ |
Tambah satu atau banyak lagu |
|
PATCH |
/playlists/{id}/tracks/reorder ★★ |
Pindahkan posisi lagu |
|
DELETE |
/playlists/{id}/tracks ★★ |
Hapus lagu dari playlist |
### Upload, event, dan sistem
|
Metode |
Path |
Fungsi |
|
POST |
/uploads ★ |
Buat sesi upload (nama, ukuran, tipe) |
|
PUT |
/uploads/{id}/file ★ |
Kirim isi file mentah, ditulis bertahap ke disk |
|
POST |
/uploads/{id}/complete ★ |
Tandai selesai, buat job pemrosesan |
|
GET |
/uploads/{id} ★ |
Status pemrosesan |
|
DELETE |
/uploads/{id} ★ |
Batalkan upload |
|
POST |
/events ★ |
Batch event putar (maks 50 per request) |
|
GET |
/media/{*key}?exp=&sig= |
File audio atau sampul dengan Range; ditolak kalau tanda tangan salah atau kedaluwarsa |
|
GET |
/healthz |
Cek hidup: database bisa dihubungi, ffmpeg ada |
|
GET |
/api/openapi.json |
Dokumentasi API dari utoipa (frontend sudah memakai tipe dari api-types) |
### Pemetaan dari rute lama
|
Rute Flask lama |
Pengganti |
Catatan |
|
POST /auth/login, /auth/register |
POST /auth/login, /auth/register |
Access token 15 menit, refresh di cookie |
|
GET, PUT /user |
GET, PATCH /me |
 |
|
GET /musics |
GET /tracks?cursor= |
Paging cursor |
|
POST /upload |
POST /uploads lalu PUT /uploads/{id}/file |
Wajib login, diproses worker |
|
GET /delete/<id> |
DELETE /tracks/{id} ★★ |
Hanya pemilik atau admin |
|
GET /stream_audio |
GET /tracks/{id}/playback ★ |
JSON berisi URL, karena elemen audio nggak bisa kirim header Authorization |
|
GET /playlists, /playlist/addmusic/.. |
/playlists, POST /playlists/{id}/tracks |
 |
|
GET /category/<nama> |
GET /categories/{slug}/tracks |
 |
|
GET /mostmusics |
GET /charts/top |
 |
|
POST /event |
POST /events |
Batch |
### Konvensi
- 
Pagination: cursor. Respons 
```
{ "items": [...], "next_cursor": "..." }, limit maks 50.
- 
Error: 
```
{ "error": { "code": "track_not_found", "message": "..." } } dengan status HTTP yang sesuai, dari satu 
```
impl IntoResponse for AppError.
- 
Perubahan yang merusak kontrak pindah ke 
```
/api/v2. Menambah field nggak dianggap merusak.
## Streaming audio, upload, dan storage
API nggak pernah mengirim byte audio dari handler bisnis. Tugasnya memeriksa izin dan memberi alamat; file dilayani route media terpisah dengan HTTP Range.
### Alur putar
- 
Frontend memanggil 
```
GET /api/v1/tracks/{id}/playback dengan header Bearer.
- 
Service cek lagu berstatus ready dan boleh diputar user ini (publik, unlisted, atau miliknya).
- 
Server memilih 
```
audio_128_key atau 
```
audio_256_key sesuai pengaturan, lalu 
```
storage.signed_url(key, 10 menit). Di lokal hasilnya 
```
/media/{key}?exp=...&sig=..., dengan sig = HMAC-SHA256(key + exp) memakai 
```
MEDIA_SIGNING_KEY.
- 
Respons: 
```
{ "url": "...", "expires_at": "...", "duration_ms": 213000, "format": "aac" }.
- 
Frontend mengisi 
```
audio.src. Handler media cek tanda tangan dan waktu (perbandingan waktu-konstan), memastikan key nggak keluar dari folder media, lalu menyerahkan ke 
```
ServeFile dari tower-http. Browser meminta potongan dengan Range dan dapat 206 Partial Content, jadi seek langsung jalan.
- 
Kalau URL kedaluwarsa di tengah lagu, AudioEngine menangkap error, minta URL baru, dan lanjut dari detik yang sama.
```
<,
    Path(key): Path]]><,
    Query(q): Query]]><,
    req: Request,
) -> Result]]>< {
    st.signer.verify(&key, q.exp, &q.sig)?;          // 403 kalau salah atau kedaluwarsa
    let path = st.storage.local_path(&key)?;          // tolak ".." dan path absolut
    let res = ServeFile::new(path).oneshot(req).await // Range, 206, 416 diurus tower-http
        .map_err(AppError::internal)?;
    Ok(res.map(Body::new))
}]]>
Route media nggak menyentuh database, jadi tetap ringan. File audio diberi 
```
Cache-Control panjang karena isinya nggak pernah berubah; lagu yang diganti dapat key baru.
### Format
- 
MVP: AAC dalam M4A di 128 kbps dan 256 kbps, loudness dinormalisasi (sekitar -14 LUFS). File asli disimpan terpisah dan nggak pernah diantar ke klien.
- 
Nanti: HLS dengan segmen 6 detik.
### Alur upload
- 
Buat sesi: 
```
POST /uploads berisi nama, ukuran, tipe. Ditolak kalau bukan MP3, M4A, FLAC, WAV, OGG atau di atas 100 MB. Server membuat baris 
```
tracks (status uploading, visibility private) dan key yang ditentukan server: 
```
originals/{user_id}/{track_id}.
- 
Kirim file: 
```
PUT /uploads/{id}/file dengan isi mentah. Handler membaca body sebagai stream (
```
Body::into_data_stream) dan menulis potongan ke file sementara dengan 
```
tokio::fs, berhenti dengan 413 kalau lewat 100 MB. Batas body default Axum dimatikan khusus di route ini (
```
DefaultBodyLimit::disable()), karena batasnya dihitung sendiri. Frontend pakai XMLHttpRequest supaya progres per file kelihatan dan bisa dibatalkan.
- 
Selesai: 
```
POST /uploads/{id}/complete cek ukuran cocok, ubah status jadi processing, dan masukkan job 
```
process_track ke tabel 
```
jobs dalam transaksi yang sama.
- 
Worker:
- 
```
ffprobe memastikan file benar-benar audio, durasi 5 detik sampai 20 menit. lofty membaca tag (judul, artis, album, nomor lagu) sebagai isian awal.
- 
```
ffmpeg membuat AAC 128 dan 256 kbps dengan filter loudnorm.
- 
```
ffmpeg mendekode ke PCM mono berkualitas rendah, lalu Rust menghitung sekitar 200 titik puncak untuk seek bar.
- 
Sampul (dari file atau upload terpisah) dikecilkan dengan crate image ke 64, 300, dan 640 px. Encode ulang sekaligus membuang EXIF.
- 
Isi 
```
search_vector, status jadi ready. Kalau gagal, status failed dengan 
```
fail_reason yang bisa dibaca pengguna; job bisa diulang tanpa upload ulang.
- 
Status: frontend memanggil 
```
GET /uploads/{id} tiap 3 detik (SSE nanti).
### Antrean job tanpa Redis
Worker mengambil job dengan 
```
SELECT ... FROM jobs WHERE status = 'queued' AND run_after <= now() ORDER BY run_after LIMIT 1 FOR UPDATE SKIP LOCKED. Job gagal dicoba ulang dengan jeda bertambah sampai 3 kali. Karena job ada di PostgreSQL, restart server nggak menghilangkan pekerjaan. Jumlah job paralel dibatasi (default 2) supaya laptop nggak berat.
### Lapisan Storage
Kode lain hanya memanggil 
```
save, 
```
open, 
```
signed_url, dan 
```
delete dari trait 
```
Storage. 
```
LocalDiskStorage menyimpan file di 
```
MEDIA_DIR (default 
```
./data/media). Kalau nanti butuh object storage, implementasi kedua (S3-compatible, misalnya Garage atau SeaweedFS yang self-host) memakai antarmuka yang sama, jadi frontend dan endpoint nggak berubah.
### Aturan upload
- 
Visibilitas awal selalu private. Mengubah ke publik butuh centang pernyataan hak milik.
- 
Batas 50 upload per hari per user.
- 
Nama file asli nggak pernah dipakai sebagai path, untuk mencegah path traversal.
- 
Lirik .lrc divalidasi formatnya sebelum disimpan.
## Pencarian
MVP memakai PostgreSQL saja, tanpa mesin cari terpisah. Ini cukup sampai ratusan ribu lagu, jauh di atas kebutuhan app pribadi.
- 
Full-text: 
```
search_vector di tracks berisi judul (bobot A), artis (B), album (C), dan lirik (D). Konfigurasi 
```
simple + 
```
unaccent, karena judul lagu sering campur bahasa.
- 
Salah ketik dan ketik sebagian: pg_trgm dengan indeks GIN di judul, artis, dan album, jadi "senja brga" tetap menemukan "Senja di Braga". Query prefix (
```
senj:*) untuk hasil sambil mengetik.
- 
Peringkat: gabungan 
```
ts_rank, kemiripan trigram, dan popularitas 7 hari dari 
```
track_stats_7d.
- 
Satu endpoint: 
```
GET /search?q=&type=all mengembalikan bagian terpisah (hasil teratas, lagu, artis, album, playlist, user), maks 5 per bagian. Filter chip memanggil 
```
type=tracks dan seterusnya dengan cursor.
- 
Privasi: semua query cari menyaring 
```
visibility = 'public' OR uploader_id = $me di SQL, bukan di kode setelah query.
- 
Real-time: frontend menunda 200 ms setelah ketikan terakhir dan membatalkan request lama. Hasil di-cache moka 60 detik per (user, query).
- 
Riwayat: item yang diketuk dari hasil cari disimpan ke 
```
recent_searches.
Kalau nanti butuh fitur seperti sinonim atau facet, opsi full Rust adalah Tantivy (library) atau Meilisearch (layanan terpisah yang juga ditulis di Rust).
## Auth dan keamanan
### Token
- 
Access token: JWT HS256 lewat jsonwebtoken, umur 15 menit, disimpan di memori frontend saja (bukan localStorage). Klaim: 
```
sub (UUID user sebagai string), 
```
role, 
```
exp, 
```
iat, 
```
jti. Dicek dengan 
```
Validation::new(Algorithm::HS256), jadi token kedaluwarsa otomatis ditolak.
- 
Refresh token: 32 byte acak, dikirim sebagai cookie httpOnly, Secure, SameSite=Lax, path 
```
/api/v1/auth, umur 30 hari, diset lewat 
```
CookieJar dari axum-extra. Database hanya menyimpan SHA-256-nya.
- 
Rotasi: tiap 
```
/auth/refresh mencabut token lama dan memberi token baru dalam 
```
family_id yang sama. Kalau token yang sudah dicabut dipakai lagi, seluruh family dicabut dan user harus login ulang.
- 
Extractor 
```
AuthUser: implementasi 
```
FromRequestParts yang membaca header Bearer, memverifikasi JWT, memuat user dari database, dan menolak user 
```
is_active = false. Handler yang butuh login cukup menambahkan 
```
user: AuthUser di argumennya.
### Bug lama yang ditutup
- 
Identity JWT dulu berupa angka. Di Nada 
```
sub selalu UUID string, ditentukan satu fungsi pembuat klaim.
- 
Hapus dan upload dulu tanpa login. Di Nada semua handler tulis wajib 
```
AuthUser, dan service memanggil 
```
require_owner_or_admin(resource, user) sebelum mengubah data. Tes otomatis memanggil tiap endpoint tulis tanpa login dan sebagai bukan pemilik.
### Password
- 
Hash Argon2id dari crate argon2 dengan parameter default, disimpan dalam format PHC (
```
$argon2id$v=19$...).
- 
Hash dan verifikasi dijalankan di 
```
tokio::task::spawn_blocking, karena sengaja berat dan nggak boleh menahan thread async.
- 
Kalau email nggak ditemukan, server tetap memverifikasi terhadap hash dummy supaya waktu respons sama.
- 
Minimal 8 karakter, dicek terhadap daftar password umum.
### Peran
|
Peran |
Boleh |
|
User |
Semua fitur dengar, upload, playlist, ubah dan hapus milik sendiri |
|
Admin |
Sembunyikan atau hapus konten siapa saja, kelola kategori, buat kode undangan |
Akun admin pertama dibuat lewat perintah CLI (
```
cargo run -p server -- create-admin), bukan lewat endpoint.
### Perlindungan lain
|
Area |
Penanganan |
|
Rahasia |
Hanya di 
```
.env (masuk 
```
.gitignore) atau env server. 
```
.env.example berisi nama variabel saja. gitleaks jalan di pre-commit dan CI. Password MongoDB dan kunci Google lama wajib dicabut di penyedianya. Frontend WASM nggak pernah memegang rahasia, karena semua isinya bisa dibaca siapa pun |
|
Validasi input |
Struct request dengan serde + validator, batas panjang di semua teks. Aturan sederhana di api-types juga dicek di frontend untuk pesan cepat, tapi server tetap yang menentukan. SQL hanya lewat parameter sqlx, nggak ada string SQL yang dirangkai |
|
Rate limit |
tower_governor per IP: login 5 per menit, register 3 per jam, API umum sekitar 120 per menit. Upload 50 per hari per user dicek di service. Respons 429 dengan Retry-After |
|
CORS |
Hanya origin frontend dari 
```
CORS_ORIGINS, bukan 
```
*, dengan credentials diizinkan untuk cookie refresh |
|
CSRF |
```
/auth/refresh dan 
```
/auth/logout hanya menerima request dengan header 
```
X-Requested-With dan Origin yang cocok |
|
Header |
CSP ketat yang mengizinkan WASM (
```
script-src 'self' 'wasm-unsafe-eval'), X-Content-Type-Options, Referrer-Policy; HSTS saat sudah di VPS dengan HTTPS |
|
File |
Tipe dicek dari isi oleh ffprobe, bukan ekstensi. Key dibuat server. Path media dinormalisasi dan wajib di dalam 
```
MEDIA_DIR |
|
Teks pengguna |
Lirik dan deskripsi dirender sebagai teks biasa lewat 
```
rsx! (otomatis di-escape); 
```
dangerous_inner_html dilarang |
|
Log |
tracing tanpa password, token, atau isi cookie; request id di tiap log |
|
Dependensi |
cargo audit dan cargo deny di CI untuk backend dan frontend, update lewat dependabot atau renovate |
|
unsafe |
```
#![forbid(unsafe_code)] di semua crate Nada |
## Setup lokal
Semuanya jalan di laptop tanpa layanan cloud. Yang dibutuhkan: Rust stable (rustup) dengan target 
```
wasm32-unknown-unknown, Dioxus CLI (
```
dx), ffmpeg + ffprobe, dan PostgreSQL 16 (lewat Docker atau terpasang langsung). Node cuma perlu kalau mau menjalankan tes end-to-end Playwright.
### Opsi A: Postgres di Docker (saran)
```
### Opsi B: tanpa Docker
Pasang PostgreSQL 16 langsung (installer Windows, Homebrew, atau apt), buat database 
```
nada, aktifkan ekstensi 
```
citext, 
```
pg_trgm, dan 
```
unaccent, lalu isi 
```
DATABASE_URL di 
```
.env. Langkah lainnya sama dengan opsi A.
### Environment variable
Daftar nama saja. Nilainya hanya ada di 
```
.env lokal atau env server, nggak pernah di repo.
|
Variabel |
Fungsi |
Contoh default lokal |
|
DATABASE_URL |
Koneksi PostgreSQL |
postgres://nada:...@localhost:5432/nada |
|
JWT_SECRET |
Kunci tanda tangan access token |
Acak 64 karakter |
|
MEDIA_SIGNING_KEY |
Kunci HMAC URL media |
Acak 64 karakter, beda dari JWT_SECRET |
|
ACCESS_TOKEN_MINUTES, REFRESH_TOKEN_DAYS |
Umur token |
15, 30 |
|
MEDIA_DIR |
Folder file audio dan sampul |
./data/media |
|
BIND_ADDR |
Alamat server API |
127.0.0.1:3000 |
|
CORS_ORIGINS |
Origin frontend |
http://localhost:8080 (dx serve) |
|
PUBLIC_BASE_URL |
Dasar URL media bertanda tangan |
http://localhost:3000 |
|
UPLOAD_MAX_MB |
Batas per file |
100 |
|
NADA_WORKER |
on atau off (worker di dalam proses) |
on |
|
WORKER_CONCURRENCY |
Job paralel |
2 |
|
REGISTRATION |
open atau invite |
invite |
|
FFMPEG_PATH, FFPROBE_PATH |
Lokasi ffmpeg kalau bukan di PATH |
(kosong) |
Alamat API untuk frontend bukan rahasia, jadi diset saat build lewat konfigurasi biasa di crate web (default 
```
http://localhost:3000).
### Dari HP di Wi-Fi yang sama
Jalankan server dengan 
```
BIND_ADDR
```
=
```
0.0.0.0:
```
300
```
0 dan frontend dengan alamat IP laptop, lalu buka dari HP. Audio dan UI jalan, tapi service worker, instal PWA, dan sebagian Media Session butuh HTTPS. Untuk itu, jalankan Caddy lokal dengan sertifikat internalnya di depan keduanya, atau tunggu VPS.
### Alat bantu dev
- 
```
dx serve sudah hot reload untuk perubahan 
```
rsx! dan CSS; perubahan logika Rust tetap compile ulang.
- 
```
bacon atau 
```
cargo watch untuk server.
- 
```
cargo sqlx prepare sebelum commit, supaya CI bisa build tanpa database.
- 
```
just (opsional) untuk menyimpan perintah di atas sebagai 
```
just dev, 
```
just test, 
```
just e2e.
## Opsi deploy VPS
Nanti kalau mau di-host, targetnya satu VPS pribadi kecil (2 vCPU, 2–4 GB RAM sudah cukup untuk satu orang sampai keluarga). Domain belum perlu sampai tahap ini.
### Bentuk deploy
|
Bagian |
Cara |
Catatan |
|
Server Rust |
Image Docker multi-stage (builder 
```
rust:slim, runtime 
```
debian:stable-slim + ffmpeg) atau binary + unit systemd |
Satu binary 
```
server, worker ikut di dalam proses |
|
Frontend |
```
dx bundle --web --release, hasilnya file statis (HTML, JS kecil, WASM, aset) disajikan Caddy |
Atau 
```
ServeDir dari server kalau mau satu proses saja. Caddy kirim 
```
.wasm dengan kompresi dan cache panjang |
|
Reverse proxy |
Caddy |
HTTPS otomatis begitu ada domain, header keamanan, gzip/zstd, satu origin untuk frontend dan 
```
/api sehingga CORS nggak perlu lagi |
|
Database |
Container PostgreSQL 16 dengan volume |
Port nggak dibuka ke internet |
|
Media |
Folder di disk VPS (volume 
```
media) |
Bisa pindah ke object storage lewat trait 
```
Storage |
|
Backup |
```
pg_dump harian + rsync/restic folder media ke tempat lain |
Simpan 7 harian dan 4 mingguan, uji restore sebulan sekali |
### Alur
- 
CI build image dan tag dengan commit.
- 
Di VPS: 
```
docker compose pull && docker compose up -d. Migrasi jalan saat server start.
- 
Cek 
```
/healthz, lalu rollback dengan tag sebelumnya kalau gagal.
### Pengerasan VPS
- 
Login SSH pakai kunci, password dan root login dimatikan.
- 
Firewall cuma buka 22, 80, 443.
- 
Secret di file env milik root (chmod 600) atau Docker secrets, nggak di image.
- 
Update OS otomatis untuk patch keamanan.
- 
Log ke journald atau file dengan rotasi, tanpa token atau isi request.
### Sebelum ada domain
Akses lewat IP pakai HTTP cuma untuk tes sebentar, karena cookie 
```
Secure dan PWA butuh HTTPS. Pilihan yang lebih aman: akses VPS lewat VPN pribadi seperti WireGuard atau Tailscale, jadi aplikasinya nggak terbuka ke publik sama sekali.
### Kapan worker dipisah
Kalau transcode bikin request lain lambat, jalankan 
```
NADA_WORKER=off di server dan tambah service 
```
worker (binary yang sama, 
```
cargo run -p worker) di compose. Antrean job tetap di Postgres, jadi nggak perlu Redis.
## Testing
Tes ditulis bareng fiturnya, bukan di akhir. Target: setiap endpoint punya tes sukses dan minimal satu tes gagal (401, 403, 404, atau 422).
|
Lapisan |
Alat |
Yang dites |
|
Unit Rust |
```
cargo test |
Aturan di 
```
core: validasi, normalisasi nama artis, tanda tangan URL media dan kedaluwarsanya |
|
Database |
```
#[sqlx::test] (database baru per tes, migrasi otomatis) |
Repo di 
```
db: query, constraint, cascade, pencarian FTS + trigram |
|
API |
```
tower::ServiceExt::oneshot ke 
```
Router |
Status dan body tiap endpoint, auth (401 tanpa token, 403 bukan pemilik), rate limit 429, validasi 422 |
|
Media |
File audio contoh kecil di 
```
tests/fixtures |
Range 206 dan 416, tanda tangan salah atau kedaluwarsa ditolak, path traversal ditolak, pipeline worker: tag terbaca, transcode jadi, durasi benar |
|
Logika frontend |
```
cargo test di crate web (kode tanpa DOM) |
Antrean, shuffle, repeat, hitung gestur dari titik pointer, refresh token saat 401 |
|
Frontend di browser |
wasm-bindgen-test di browser headless |
AudioEngine dan modul platform: set src, play, seek, event ended |
|
E2E |
Playwright (desktop dan mobile viewport) |
Daftar lewat undangan, login, upload, putar, seek, pindah halaman tanpa musik berhenti, playlist, cari, gestur geser |
|
Aksesibilitas dan performa |
axe di Playwright, Lighthouse CI |
Kontras, label, fokus keyboard, ukuran WASM dan skor performa terhadap target PRD |
### CI (GitHub Actions atau sejenis)
- 
```
cargo fmt --check, 
```
cargo clippy -- -D warnings (termasuk crate web untuk target 
```
wasm32-unknown-unknown), 
```
cargo test dengan service Postgres.
- 
```
cargo sqlx prepare --check supaya query offline nggak basi.
- 
```
cargo audit dan 
```
cargo deny untuk crate rentan atau lisensi bermasalah.
- 
gitleaks untuk mencegah secret masuk repo lagi, belajar dari app lama.
- 
```
dx bundle --web --release, lalu catat ukuran WASM dan gagal kalau lewat batas di PRD.
- 
Playwright dan axe terhadap hasil bundle.
- 
Kontrak API nggak perlu dicek terpisah: server dan frontend sama-sama memakai api-types, jadi beda kontrak sudah gagal di kompilasi.
## Tahapan build
Lima tahap mengikuti desain Nada. Tahap 1 sampai 4 adalah MVP. Tiap tahap selesai kalau bisa dipakai beneran di laptop, tesnya hijau, dan CI lolos.
|
Tahap |
Isi |
Selesai kalau |
|
1. Fondasi |
Spike Dioxus 1 sampai 2 hari (AudioEngine, satu gestur geser, Media Session di HP sungguhan), workspace dan crate termasuk api-types, config dari env, migrasi awal, auth (daftar lewat undangan, login, refresh, logout, create-admin), AppShell Dioxus kosong dengan sidebar dan bar player, CI |
Spike lolos di HP, bisa login, 
```
/v1/me jalan, tes auth hijau, ukuran WASM tercatat |
|
2. Player |
Upload terstream, worker (tag, sampul, transcode, waveform opsional), URL media bertanda tangan, AudioEngine, antrean, mini dan full player, Media Session, gestur dasar |
Upload satu lagu, muncul di Library, bisa diputar dan di-seek, musik nggak putus saat pindah halaman |
|
3. Koleksi |
Like, playlist (buat, ubah, urutkan dengan tarik, hapus), Library dengan filter, halaman album dan artis, riwayat putar |
Alur 3–5 di PRD jalan dari ujung ke ujung |
|
4. Cari |
FTS + trigram, hasil per jenis, pencarian terakhir, Beranda (lanjutkan, sering diputar) dari track_stats_7d, PWA dan offline shell |
Semua kriteria selesai di PRD tercentang |
|
5. Bonus |
Lirik, equalizer, crossfade, berbagi playlist antar akun, Tantivy atau Meilisearch kalau pencarian Postgres sudah kurang, percobaan versi desktop Dioxus |
Sesuai prioritas Rilis 2 di PRD |
Urutan di dalam tiap tahap: tipe di api-types dan skema dulu, lalu repo dan endpoint plus tesnya, lalu layar. Dengan begitu frontend selalu dibangun di atas API yang sudah ada, dengan tipe yang sama persis.
## Keputusan terbuka
Sudah diputuskan: frontend pakai Dioxus, web dulu (Stunob, 11 Desember 2026).
|
Keputusan |
Pilihan |
Saran |
|
Database tanpa Docker |
PostgreSQL atau SQLite |
Tetap PostgreSQL. SQLite lebih gampang dipasang, tapi FTS, pg_trgm, dan SKIP LOCKED harus ditulis ulang |
|
Worker |
Di dalam proses server atau proses terpisah |
Di dalam proses dulu (lebih sederhana), pisah kalau transcode bikin lambat |
|
Pendaftaran |
Terbuka atau lewat undangan |
Lewat undangan, karena app ini pribadi |
|
Akses dari HP |
LAN dengan HTTPS lokal (Caddy) atau tunggu VPS |
HTTPS lokal kalau mau tes PWA sekarang, selain itu tunggu VPS |
|
Format simpan |
Simpan file asli + AAC hasil transcode, atau cuma hasil transcode |
Simpan keduanya. Asli untuk arsip, hasil transcode untuk diputar |
|
Versi desktop atau mobile Dioxus |
Kapan mulai; audio lewat webview atau pemutar native |
Setelah MVP web selesai, mulai dari desktop karena paling dekat dengan web |
## Referensi
- 
PRD Nada (versi Rust), dokumen pasangan SDD ini.
- 
Desain Nada (layar desktop dan mobile, gestur, tahapan).
- 
Dokumentasi crate yang dicek: axum, tower-http, sqlx, jsonwebtoken, argon2, tower_governor, axum-extra, lofty, dan Dioxus (router dengan layout dan Outlet, signals, use_resource, onmounted ke web-sys, document::eval, dx CLI).
- 
Spotify, Apple Music, dan YouTube Music sebagai acuan AMATI DAN TIRU untuk layout, alur, dan arsitektur.
