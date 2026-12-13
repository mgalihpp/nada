# Tes end to end

Dua script yang menjalankan Nada dari ujung ke ujung, di luar `cargo test`:

| Script | Isi |
|---|---|
| `api_flow.py` | Daftar, masuk, upload MP3/M4A/FLAC/WAV/OGG sampai siap, tolak file palsu, seek (HTTP Range), like, playlist (buat, tambah, urutkan, ubah, hapus), cari, riwayat, rekomendasi, dan cek 401/403 untuk pengguna lain |
| `browser_flow.mjs` | Lewat Chromium di desktop (1280x800) dan mobile (390x844): masuk lewat form, putar lagu, musik tetap jalan saat pindah halaman, pemutar penuh dan piringan berputar, tiap halaman utama tampil tanpa error, buka playlist, album, artis. Screenshot tiap langkah disimpan di `e2e/shots/` |

## Yang dibutuhkan

- Backend dan database jalan seperti di README utama, dengan `REGISTRATION=open`.
- Data contoh dari `scripts/seed-dev.sh` (akun `nada_seed` dipakai sebagai pengguna kedua).
- ffmpeg di `PATH` (untuk membuat file audio tes).
- Python 3 (tanpa paket tambahan) dan Node 20 atau lebih baru.

## Cara jalanin

Build web dan sajikan dari backend, supaya browser cukup bicara dengan satu port:

```sh
CARGO_TARGET_DIR=crates/web/target-web dx build -p web
WEB_DIST=crates/web/target-web/dx/web/debug/web/public REGISTRATION=open cargo run -p server -- serve
```

Di terminal lain, dari root repo:

```sh
scripts/seed-dev.sh
python3 e2e/api_flow.py

cd e2e
npm install
npx playwright install chromium
node browser_flow.mjs
```

Alamat backend bisa diganti dengan `NADA_URL` (bawaan `http://localhost:3000`). Kalau pakai `dx serve`,
isi `NADA_URL=http://localhost:8080`. Akun untuk tes browser bisa diganti dengan `NADA_LOGIN` dan
`NADA_PASSWORD`, folder screenshot dengan `NADA_SHOTS`.

Kedua script keluar dengan kode 0 kalau semua cek lolos, dan 1 kalau ada yang gagal.

## Catatan

- Backend membatasi jumlah pendaftaran per alamat IP. Kalau `api_flow.py` dapat 429 saat daftar,
  tunggu sebentar atau restart backend.
- `api_flow.py` meninggalkan satu akun `e2e…` dengan beberapa lagu pribadi di database dev.
- Belum dicek di sini: upload lewat tombol pilih file di UI, kontrol lock screen di HP sungguhan,
  Firefox dan Safari.
