# Nada

Nada adalah aplikasi streaming musik untuk lagu yang diunggah sendiri oleh penggunanya.
Backend memakai Rust (Axum, sqlx, PostgreSQL), frontend memakai Rust ke WebAssembly (Dioxus,
Tailwind v4). Kebutuhan produk ada di [docs/PRD.md](docs/PRD.md), rancangan teknis di
[docs/SDD.md](docs/SDD.md), dan desain layar di `docs/design/`.

## Isi repo

| Crate | Isi |
|---|---|
| `crates/api-types` | DTO, ID, enum dan validasi bersama backend dan frontend |
| `crates/core` | Aturan bisnis murni: kebijakan akses, normalisasi, validasi |
| `crates/db` | Query sqlx dan migrasi (`crates/db/migrations`) |
| `crates/media` | ffprobe, transcode, waveform, cover |
| `crates/storage` | Penyimpanan file lokal dan URL bertanda tangan |
| `crates/worker` | Antrean proses upload di Postgres |
| `crates/server` | Router Axum, auth, CLI admin |
| `crates/web` | Aplikasi Dioxus |

## Setup dalam 15 menit

Langkah ini untuk Windows (Git Bash) dan Linux/macOS. Semua perintah dijalankan dari root repo.

### 1. Pasang alat

- Rust stable 1.87 atau lebih baru, dengan target WASM:

  ```sh
  rustup target add wasm32-unknown-unknown
  ```

- Dioxus CLI 0.7:

  ```sh
  cargo install dioxus-cli --version 0.7.12 --locked
  ```

- PostgreSQL 15 atau lebih baru. Butuh `initdb`, `pg_ctl` dan `createdb`.
- ffmpeg dan ffprobe. Taruh di `PATH`, atau isi `FFMPEG_PATH` dan `FFPROBE_PATH` di `.env`.

### 2. Siapkan database

Cluster terpisah di port 5433 supaya tidak bentrok dengan Postgres lain di mesinmu:

```sh
initdb -D data/pg -U nada --auth=trust
pg_ctl -D data/pg -o "-p 5433" -l data/pg.log start
createdb -h localhost -p 5433 -U nada nada
```

Auth `trust` hanya untuk dev lokal. Server menjalankan migrasi sendiri saat start.

### 3. Isi `.env`

```sh
cp .env.example .env
```

Isi `JWT_SECRET` dan `MEDIA_SIGNING_KEY` dengan dua string acak berbeda, masing-masing minimal
32 karakter, misalnya dari `openssl rand -hex 32`. Jangan pernah commit `.env`.

### 4. Jalankan backend

```sh
cargo run -p server -- serve
```

Backend mendengarkan di `127.0.0.1:3000`. Cek dengan `curl http://127.0.0.1:3000/healthz`.

### 5. Jalankan frontend

Di terminal kedua:

```sh
CARGO_TARGET_DIR=crates/web/target-web dx serve -p web --port 8080
```

Buka <http://localhost:8080>. dx meneruskan `/api` dan `/media` ke backend, jadi browser hanya
bicara dengan satu origin. Jalankan `dx` dari root repo, bukan dari `crates/web`.

### 6. Buat akun

Dengan `REGISTRATION=invite` (bawaan), buat admin lalu kode undangan:

```sh
NADA_ADMIN_PASSWORD='ganti-password-ini' cargo run -p server -- create-admin admin@contoh.id admin
cargo run -p server -- create-invite 7
```

Kode undangan dipakai di halaman daftar. Dengan `REGISTRATION=open` siapa pun bisa mendaftar.

### 7. Isi data contoh (opsional)

Dengan backend hidup dan `REGISTRATION=open`:

```sh
scripts/seed-dev.sh
```

Script membuat tiga pengguna, 24 lagu pendek hasil ffmpeg, playlist, like dan riwayat putar.
Akun tercatat di `data/dev-accounts.txt`. Script aman dijalankan ulang.

## Email

Link reset password tidak dikirim lewat SMTP. Server menulisnya ke log (outbox lokal) dengan
target `nada::outbox`. Cari baris itu di output backend.

## Dokumentasi API

Spesifikasi OpenAPI 3.1 tersedia di <http://127.0.0.1:3000/api/openapi.json>. Semua endpoint ada
di bawah `/api/v1`. Endpoint selain auth butuh header `Authorization: Bearer <token>`. Request
yang menulis data butuh header `x-requested-with: nada`.

## Tes dan lint

Tes backend memakai database sungguhan. Setiap tes membuat database sementara di cluster dari
`DATABASE_URL`.

```sh
cargo test --workspace
cargo clippy --workspace --tests -- -D warnings
CARGO_TARGET_DIR=crates/web/target-web cargo clippy -p web --target wasm32-unknown-unknown -- -D warnings
```

Di Windows, matikan backend sebelum `cargo test -p server`, karena `server.exe` yang sedang jalan
terkunci dan tidak bisa ditimpa.

## Build produksi

```sh
CARGO_TARGET_DIR=crates/web/target-web dx bundle -p web --release
cargo build -p server --release
```

Isi `WEB_DIST` di `.env` dengan folder `public` yang dicetak `dx bundle`. Backend lalu menyajikan
aplikasi web dan API dari satu port. Set `PUBLIC_BASE_URL` ke alamat publik backend.

## Deploy ke VPS

```sh
scripts/deploy.sh          # backend dan frontend
scripts/deploy.sh server   # backend saja
scripts/deploy.sh web      # frontend saja
scripts/deploy.sh rollback # kembali ke versi sebelumnya
```

Backend di-build di Docker (`rust:1-bullseye`, glibc sama dengan VPS Debian 11), jadi Docker
Desktop harus jalan. Script mengunggah ke `/opt/nada`, me-restart service systemd `nada`, lalu
mengecek alamat publik. Versi sebelumnya disimpan sebagai `server.prev` dan `public.prev`.

## Yang belum ada

- Streaming HLS. Audio disajikan sebagai file utuh lewat URL bertanda tangan dengan dukungan
  `Range`.
- Pengiriman email sungguhan. Lihat bagian Email.
