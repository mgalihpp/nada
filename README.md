<div align="center">
  <img src="crates/web/public/icons/logo.svg" alt="Logo Nada" width="96" height="96">

  <h1>Nada</h1>

  <p>Aplikasi streaming musik untuk lagu yang kamu unggah sendiri, ditulis penuh dengan Rust.</p>

  <p>
    <img src="https://img.shields.io/badge/Rust-2024-orange?logo=rust" alt="Rust 2024">
    <img src="https://img.shields.io/badge/Axum-0.8-blue" alt="Axum">
    <img src="https://img.shields.io/badge/Dioxus-0.7-purple" alt="Dioxus">
    <img src="https://img.shields.io/badge/PostgreSQL-15%2B-336791?logo=postgresql&logoColor=white" alt="PostgreSQL">
    <img src="https://img.shields.io/badge/license-MIT-green" alt="Lisensi MIT">
  </p>
</div>

## Daftar isi

- [Overview](#overview)
- [Fitur](#fitur)
- [Tech stack](#tech-stack)
- [Struktur proyek](#struktur-proyek)
- [Prasyarat](#prasyarat)
- [Instalasi](#instalasi)
- [Menjalankan aplikasi](#menjalankan-aplikasi)
- [Tes](#tes)
- [Build dan deploy](#build-dan-deploy)
- [Dokumentasi](#dokumentasi)
- [Lisensi](#lisensi)

## Overview

Nada adalah web app streaming musik untuk desktop dan HP (PWA). Kamu mengunggah lagu sendiri,
menyusunnya ke playlist, mencarinya, lalu memutarnya tanpa musik terputus saat pindah halaman.
Backend dan frontend sama-sama ditulis dengan Rust: frontend dikompilasi ke WebAssembly.

## Fitur

- Daftar dan masuk dengan email atau username, dengan mode undangan atau terbuka
- Upload lagu (MP3, M4A, FLAC, WAV, OGG), lalu diproses otomatis: transcode, waveform, sampul
- Player global yang tetap jalan saat pindah halaman, dengan antrean dan seek
- Playlist, like, riwayat putar, dan rekomendasi
- Pencarian lagu, album, dan artis
- Halaman album, artis, kategori, dan mood
- Audio disajikan lewat URL bertanda tangan dengan dukungan HTTP Range
- Tampilan desktop dan mobile, bisa dipasang sebagai PWA

## Tech stack

| Bagian | Teknologi |
|---|---|
| Frontend | Dioxus 0.7 (Rust ke WASM), Tailwind v4 |
| Backend | Axum, tokio, sqlx |
| Database | PostgreSQL 15+ |
| Media | ffmpeg dan ffprobe |
| Tes E2E | Python 3, Node 20 + Playwright |

## Struktur proyek

```
crates/
├── api-types   DTO, ID, enum dan validasi bersama backend dan frontend
├── core        Aturan bisnis murni: kebijakan akses, normalisasi, validasi
├── db          Query sqlx dan migrasi
├── media       ffprobe, transcode, waveform, sampul
├── storage     Penyimpanan file lokal dan URL bertanda tangan
├── worker      Antrean proses upload di Postgres
├── server      Router Axum, auth, CLI admin
└── web         Aplikasi Dioxus
docs/           PRD, SDD, dan desain layar
e2e/            Tes end to end (API dan browser)
scripts/        Seed data dev dan deploy
```

## Prasyarat

- [Rust](https://rustup.rs) stable 1.87 atau lebih baru
- [Dioxus CLI](https://dioxuslabs.com) 0.7
- [PostgreSQL](https://www.postgresql.org) 15 atau lebih baru (`initdb`, `pg_ctl`, `createdb`)
- [ffmpeg](https://ffmpeg.org) dan ffprobe di `PATH`

Semua perintah di bawah dijalankan dari root repo, di Linux/macOS atau Git Bash di Windows.

## Instalasi

1. Clone repo:

   ```sh
   git clone https://github.com/mgalihpp/nada.git
   cd nada
   ```

2. Pasang target WASM dan Dioxus CLI:

   ```sh
   rustup target add wasm32-unknown-unknown
   cargo install dioxus-cli --version 0.7.12 --locked
   ```

3. Siapkan database di port 5433, supaya tidak bentrok dengan Postgres lain:

   ```sh
   initdb -D data/pg -U nada --auth=trust
   pg_ctl -D data/pg -o "-p 5433" -l data/pg.log start
   createdb -h localhost -p 5433 -U nada nada
   ```

   Auth `trust` hanya untuk dev lokal. Migrasi berjalan otomatis saat server start.

4. Salin `.env.example` ke `.env`:

   ```sh
   cp .env.example .env
   ```

   Isi `JWT_SECRET` dan `MEDIA_SIGNING_KEY` dengan dua string acak berbeda, minimal 32 karakter,
   misalnya dari `openssl rand -hex 32`. Jangan commit `.env`.

## Menjalankan aplikasi

1. Jalankan backend (mendengarkan di `127.0.0.1:3000`):

   ```sh
   cargo run -p server -- serve
   ```

2. Di terminal kedua, jalankan frontend:

   ```sh
   CARGO_TARGET_DIR=crates/web/target-web dx serve -p web --port 8080
   ```

3. Buka <http://localhost:8080>.

4. Buat akun admin dan kode undangan (mode bawaan `REGISTRATION=invite`):

   ```sh
   NADA_ADMIN_PASSWORD='ganti-password-ini' cargo run -p server -- create-admin admin@contoh.id admin
   cargo run -p server -- create-invite 7
   ```

   Dengan `REGISTRATION=open`, siapa pun bisa mendaftar tanpa kode.

5. Opsional: isi data contoh (butuh backend hidup dan `REGISTRATION=open`):

   ```sh
   scripts/seed-dev.sh
   ```

   Akun contoh tercatat di `data/dev-accounts.txt`.

> Link reset password tidak dikirim lewat email. Server menulisnya ke log dengan target
> `nada::outbox`.

## Tes

```sh
cargo test --workspace
cargo clippy --workspace --tests -- -D warnings
```

Tes backend membuat database sementara di cluster dari `DATABASE_URL`. Di Windows, matikan
backend dulu sebelum `cargo test -p server`. Tes end to end ada di [e2e/README.md](e2e/README.md).

## Build dan deploy

Build produksi:

```sh
CARGO_TARGET_DIR=crates/web/target-web dx bundle -p web --release
cargo build -p server --release
```

Isi `WEB_DIST` di `.env` dengan folder `public` hasil `dx bundle`, supaya backend menyajikan web
dan API dari satu port.

Deploy ke VPS (butuh Docker yang sedang jalan):

```sh
scripts/deploy.sh          # backend dan frontend
scripts/deploy.sh rollback # kembali ke versi sebelumnya
```

## Dokumentasi

- Kebutuhan produk: [docs/PRD.md](docs/PRD.md)
- Rancangan teknis: [docs/SDD.md](docs/SDD.md)
- Desain layar: [docs/design/](docs/design/)
- API: spesifikasi OpenAPI 3.1 di `http://127.0.0.1:3000/api/openapi.json`, tampilan interaktifnya di `http://127.0.0.1:3000/api/docs`
- Atribusi gambar dan lagu: [CREDITS.md](CREDITS.md)

## Lisensi

MIT. Lihat `license` di [Cargo.toml](Cargo.toml).
