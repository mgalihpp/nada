
# PRD Nada (versi Rust)
2026-12-11 · Stunob
## Ringkasan produk
Nada versi Rust adalah web app streaming musik untuk desktop dan HP (PWA) dengan backend Rust, yang jalan penuh di laptop sendiri dulu. Fiturnya sama dengan desain Nada: upload lagu sendiri, bikin playlist, cari, dan dengar tanpa musiknya putus saat pindah halaman.
Dokumen ini terpisah dari PRD Nada versi Python. Isi fitur dan alur sama, yang beda adalah stack backend, cara jalan (lokal dulu, VPS pribadi kalau nanti dihosting), dan beberapa keputusan yang sudah diambil Stunob.
|
Bagian |
App lama (music_player) |
Nada versi Rust |
|
Frontend |
React 18 + Vite + Tailwind + SWR |
Dioxus (Rust, jalan di browser sebagai WASM), shell tetap, player global, PWA. Nanti bisa dibawa ke desktop atau mobile dari kode yang sama |
|
Backend |
Flask + SQLAlchemy + MySQL |
Rust: Axum + tokio + sqlx + PostgreSQL, worker audio di Rust + ffmpeg |
|
Jalan di mana |
Host publik (pythonanywhere, Vercel) |
Laptop sendiri dulu; nanti VPS pribadi |
|
Audio |
File utuh lewat /stream_audio |
AAC 128/256 kbps lewat URL bertanda tangan dengan HTTP Range |
|
Keamanan |
Rahasia ke-commit, hapus dan upload tanpa login |
Rahasia di .env, semua aksi tulis wajib login dan cek pemilik |
|
Data |
MySQL lama |
Mulai dari kosong, hanya kategori yang diisi awal |
Sumber desain: kanvas Desain Nada berisi 15 layar desktop (D01 sampai D15), 23 layar mobile (M01 sampai M23), 3 papan UX, dan 2 papan arsitektur.
## Tujuan dan prinsip
MVP berhasil kalau semua fitur app lama jalan lagi dengan aman di laptop, dengan player yang terasa seperti app musik besar.
- 
Musik nggak pernah putus: pindah halaman, buka dialog, atau refresh data nggak menghentikan lagu.
- 
Maksimal 2 ketukan ke lagu: dari beranda, quick picks sekali ketuk langsung putar. Dari cari: ketik, lalu ketuk hasil.
- 
Aman dari awal: semua aksi tulis wajib login dan cek pemilik, rahasia hanya di environment, password di-hash Argon2id.
- 
Satu desain untuk dua ukuran: layout desktop tiga panel dan mobile dengan tab bar dan mini player, dari satu kode frontend.
- 
Satu bahasa: backend dan frontend sama-sama Rust, jadi tipe data request dan respons dipakai bersama dan beda kontrak ketahuan saat kompilasi.
- 
Lokal dulu: satu perintah menjalankan database, lalu 
```
cargo run -p server dan 
```
dx serve sudah cukup. Nggak ada layanan cloud atau berbayar.
- 
Siap pindah ke VPS: susunan yang sama bisa dipindah ke satu VPS pribadi tanpa mengubah kode, cukup ganti environment.
### Prinsip AMATI DAN TIRU
Tata letak, navigasi, cara kerja player, gestur, dan arsitektur diambil dari pola yang sudah terbukti di Spotify, Apple Music, dan YouTube Music, lalu dibuat ulang sendiri. Yang ditiru adalah pola dan cara membangunnya, bukan kode atau aset mereka.
|
Ditiru dari |
Pola |
Di Nada |
|
Spotify Web |
Shell tetap dengan sidebar, area tengah, panel kanan, dan player bar |
AppShell yang nggak pernah di-unmount, player di luar router |
|
Spotify, YouTube Music |
Izin dan byte audio dipisah |
API Rust cuma cek izin lalu kasih URL bertanda tangan; file dilayani terpisah dengan Range |
|
Apple Music |
Mini player yang diusap naik jadi player penuh |
Gestur mini player di mobile, player penuh sebagai overlay |
|
YouTube Music |
Chip mood di beranda |
Chip kategori dan mood di Beranda |
|
Semua |
Antrean dengan bagian "berikutnya dari" konteks asal |
Antrean tiga bagian di panel kanan atau sheet |
Nama, logo, warna (amber #FFB13D + lilac #A99BFF di atas #0B0C10), ikon, dan gambar tetap milik Nada.
## Pengguna
Pengguna pertama adalah Stunob sendiri dan lingkaran dekatnya, karena app jalan di laptop dan nanti di VPS pribadi.
|
Pengguna |
Kebutuhannya |
Yang Nada kasih |
|
Stunob sebagai pemilik dan developer |
Proyek portofolio Rust yang rapi dan bisa dikembangkan |
Arsitektur jelas, aman, teruji, dan terdokumentasi |
|
Pendengar dengan koleksi file sendiri |
Dengar lagu miliknya di laptop dan HP tanpa repot sinkron file |
Upload sekali, putar di mana saja di jaringan yang sama, antrean nyambung |
|
Teman yang diajak dengar |
Langsung putar tanpa belajar app baru |
Pola yang familiar dari app besar, akun dibuat sendiri |
Masalah app lama yang harus selesai di versi ini, dari cek repo 11 Desember 2026:
- 
Password MongoDB Atlas ada di kode, dan kunci service account Google pernah ke-commit di riwayat git.
- 
Route hapus lagu, hapus playlist, tambah ke playlist, dan upload bisa dipanggil tanpa login.
- 
Identity JWT berupa angka, jadi semua route yang butuh login gagal di instalasi baru.
- 
Nggak ada skema atau migrasi database, dan password disimpan tanpa hash.
- 
Player belum punya antrean, lirik, lagu disukai, atau halaman album dan artis. Musik berhenti saat state halaman berubah.
## Fitur dan prioritas
MVP berisi 21 fitur: semua fitur app lama plus fondasi player. Rilis 2 menambah fitur yang bikin Nada terasa lengkap, dan Nanti berisi fitur yang butuh data atau infrastruktur lebih banyak. Kode layar merujuk ke kanvas desain.
|
Fitur |
Desktop |
Mobile |
Prioritas |
Catatan |
|
Daftar, masuk, keluar |
D01 |
M01, M02, M03 |
MVP |
Email atau username + kata sandi |
|
Beranda: sapaan, chip mood, quick picks, rak lagu |
D02 |
M05 |
MVP |
Rak: paling sering diputar minggu ini, baru diunggah |
|
Semua lagu dengan paging |
D02 (Lihat semua) |
M05 |
MVP |
Pengganti /musics |
|
Kategori dan mood |
D05 |
M08 |
MVP |
Kategori lama tetap: 70-an, 80-an, galau, senang |
|
Cari: riwayat, jelajah kategori, hasil real-time, filter |
D03, D04 |
M06, M07 |
MVP |
Filter: Semua, Lagu, Artis, Album, Playlist, Upload kamu, Profil |
|
Player global: putar, jeda, seek, volume, acak, ulangi |
Player bar, D10 |
Mini player, M13 |
MVP |
Hidup di luar router |
|
Seek bar gelombang suara |
Player bar, D10 |
M13 |
MVP |
Puncak gelombang dibuat worker Rust |
|
Antrean: tambah, putar berikutnya, urutkan, hapus + Urungkan |
D08 (panel) |
M15 |
MVP |
Disimpan lokal di browser dulu |
|
Media Session (tombol media, lock screen) |
Semua |
Semua |
MVP |
Murah, efeknya besar di HP |
|
Lagu disukai |
D06 |
M09 |
MVP |
Tombol hati, ketuk dua kali sampul |
|
Koleksi: playlist, album, artis, upload kamu, urut, grid/list |
D06 |
M09 |
MVP |
 |
|
Playlist: buat, ubah, hapus, isi banyak lagu, urutkan |
D07, D12 |
M10, M17, M18 |
MVP |
Hapus pakai dialog, hapus lagu pakai Urungkan |
|
Menu aksi lagu |
D12 (klik kanan) |
M16 (tekan lama) |
MVP |
 |
|
Halaman album dan artis |
D08, D09 |
M11, M12 |
MVP |
Dibuat dari data upload |
|
Upload banyak lagu + sampul + detail |
D11 |
M19 |
MVP |
MP3, M4A, FLAC, WAV, OGG, maks 100 MB per file, default pribadi |
|
Hapus dan ubah lagu milik sendiri |
D12 |
M16 |
MVP |
Cuma pemilik atau admin |
|
Profil: lihat dan edit, foto |
D13 |
M20 |
MVP |
Statistik masuk Rilis 2 |
|
Pengaturan tampilan: tema gelap, terang, sistem |
D14 |
M21, M23 |
MVP |
 |
|
Pintasan keyboard inti + daftar ? |
Semua |
- |
MVP |
Spasi, Ctrl+K, panah, M, L, Q, Esc |
|
Gestur inti: geser mini player naik dan turun, tekan lama |
- |
M05, M13, M16 |
MVP |
Gestur lain di Rilis 2 |
|
State loading, kosong, error |
D15 |
M22 |
MVP |
Skeleton ikut bentuk konten |
|
Pilih selera saat daftar (min. 3 artis) |
- |
M04 |
Rilis 2 |
Butuh data artis yang cukup |
|
Lirik tersinkron (LRC) |
D10 |
M14 |
Rilis 2 |
Lirik diisi saat upload |
|
Antrean dan posisi lagu sinkron antar device |
Semua |
Semua |
Rilis 2 |
Lanjut dari detik terakhir |
|
Gestur lanjutan: geser baris, seret urutan, geser mini player kiri dan kanan, tarik muat ulang |
- |
M09, M10, M15 |
Rilis 2 |
 |
|
Crossfade, autoplay lagu mirip, normalisasi volume |
D14 |
M21 |
Rilis 2 |
 |
|
Ukuran teks, kurangi animasi, sesi pribadi |
D14 |
M21 |
Rilis 2 |
 |
|
Ikuti artis dan pengguna, statistik profil |
D09, D13 |
M12, M20 |
Rilis 2 |
 |
|
Bagikan link lagu atau playlist |
D12 |
M16 |
Rilis 2 |
Salin link dulu |
|
Mode offline: unduh lagu, banner offline |
D15 |
M22 |
Nanti |
Service worker + penyimpanan lokal |
|
Rekomendasi personal dari event putar, skip, suka |
D02 |
M05 |
Nanti |
MVP pakai paling sering diputar + kategori |
|
Masuk lewat link email, lupa kata sandi |
D01 |
M02 |
Nanti |
Butuh layanan email, nggak ada di lokal |
|
Streaming HLS multi-bitrate |
- |
- |
Nanti |
MVP cukup file AAC + Range |
## Alur utama
Empat tujuan utama (Beranda, Cari, Koleksi, Upload) ada di sidebar desktop dan tab bar mobile. Player, antrean, menu aksi, dan dialog adalah lapisan di atas halaman, jadi membukanya nggak mengganti halaman di bawahnya.
### 1. Daftar sampai putar lagu pertama
- 
Mobile: Sambutan (M01), ketuk Daftar gratis. Desktop: tab Daftar di D01.
- 
Isi email, username, kata sandi (M03). Error tampil di bawah kolom dan dibacakan screen reader.
- 
Masuk ke Beranda (M05, D02). Karena data mulai kosong, Beranda pertama menampilkan ajakan upload dan kategori. Begitu ada lagu, ketuk satu quick pick, lagu langsung jalan dan mini player muncul.
### 2. Putar dan kontrol player
- 
Ketuk lagu di daftar mana pun. Konteksnya (playlist, album, kategori) jadi isi antrean berikutnya.
- 
Mobile: geser mini player ke atas untuk membuka player penuh (M13), geser ke bawah untuk menutup. Posisi scroll halaman tetap.
- 
Desktop: player bar selalu di bawah. Klik sampul atau tekan F untuk layar penuh (D10), Esc untuk keluar.
### 3. Cari lalu putar
- 
Buka Cari (D03, M06) atau tekan Ctrl+K. Sebelum mengetik, layar menampilkan pencarian terakhir dan kategori jelajah.
- 
Ketik. Hasil muncul real-time setelah jeda ketik singkat (D04, M07): hasil teratas, lagu, artis, album, playlist.
- 
Pilih filter chip kalau perlu, lalu ketuk hasil untuk memutar atau membuka halamannya. Hasil yang diketuk masuk ke riwayat.
### 4. Simpan ke playlist
- 
Desktop: klik kanan baris lagu atau tombol titik tiga (D12). Mobile: tekan lama baris lagu (M16), ada getaran ringan.
- 
Pilih Tambah ke playlist. Desktop membuka submenu dengan kotak cari, mobile membuka sheet yang bisa pilih banyak (M17).
- 
Pilih playlist, atau Playlist baru (M18). Toast "Ditambahkan ke ..." muncul dengan tombol Urungkan selama 5 detik.
### 5. Upload lagu
- 
Buka Upload (D11, M19). Seret banyak file ke area upload atau pilih dari perangkat.
- 
Tiap file punya progres sendiri dan bisa dibatalkan. Format yang ditolak langsung ditandai.
- 
Isi judul, artis, kategori, album, sampul, lirik LRC (opsional). Visibilitas default Pribadi; pengguna bisa ganti ke Unlisted atau Publik.
- 
Simpan. Pemrosesan jalan di belakang, pengguna boleh pindah halaman. Notifikasi muncul saat lagu siap diputar.
### 6. Atur antrean
- 
Desktop: tekan Q atau tombol antrean, panel kanan berganti jadi antrean (D08). Mobile: tombol antrean di player penuh (M15).
- 
Antrean dibagi tiga: Sedang diputar, Kamu tambahkan, dan Berikutnya dari (konteks asal).
- 
Seret untuk mengubah urutan. Hapus satu lagu memunculkan toast Urungkan.
### 7. Saat ada masalah
- 
Server nggak bisa dihubungi: halaman menampilkan pesan dan tombol Coba lagi (D15, M22). Lagu yang sedang diputar tetap jalan selama sudah ter-buffer.
- 
Sesi habis: token diperbarui diam-diam. Kalau gagal, pengguna diarahkan ke Masuk lalu kembali ke halaman tadi.
- 
URL audio kedaluwarsa di tengah lagu: player minta URL baru dan lanjut dari detik yang sama tanpa terdengar putus.
## Gestur dan keyboard
Semua gestur punya tombol cadangan yang kelihatan, jadi pengguna keyboard dan screen reader tetap bisa melakukan semua aksi.
|
Gestur (mobile) |
Aksi |
Prioritas |
|
Geser mini player ke atas |
Buka player penuh (ambang 30% atau lemparan cepat) |
MVP |
|
Geser player penuh ke bawah |
Tutup, kembali ke halaman yang sama |
MVP |
|
Tekan lama baris lagu |
Buka menu aksi lagu, getaran ringan |
MVP |
|
Ketuk dua kali sampul di player penuh |
Suka atau batal suka |
MVP |
|
Geser mini player kiri atau kanan |
Lagu sebelumnya atau berikutnya |
Rilis 2 |
|
Geser ke atas di player penuh |
Buka lirik |
Rilis 2 |
|
Geser baris antrean ke kiri |
Hapus dari antrean dengan Urungkan |
Rilis 2 |
|
Seret pegangan baris |
Ubah urutan playlist atau antrean |
Rilis 2 |
|
Tarik layar ke bawah |
Muat ulang data |
Rilis 2 |
|
Tombol (desktop) |
Aksi |
|
Spasi |
Putar atau jeda |
|
Ctrl+K |
Buka Cari |
|
Panah kiri dan kanan |
Lompat 5 detik |
|
Shift + panah kiri dan kanan |
Lagu sebelumnya atau berikutnya |
|
Panah atas dan bawah |
Volume |
|
M |
Bisu |
|
S, R |
Acak, ulangi |
|
L |
Suka lagu yang sedang diputar |
|
Q |
Buka atau tutup antrean |
|
Y |
Lirik (Rilis 2) |
|
F |
Layar penuh |
|
Esc |
Tutup overlay |
|
? |
Daftar semua pintasan |
Pintasan nonaktif saat fokus ada di kolom input.
## Kebutuhan non-fungsional
Angka di bawah adalah target awal MVP, diukur di build release (
```
cargo build --release dan 
```
dx bundle --web --release). Kalau ternyata nggak realistis, ubah angkanya di sini, jangan diam-diam di kode.
|
Aspek |
Target |
|
Mulai putar |
Dari ketuk sampai suara keluar di bawah 1 detik di jaringan lokal (laptop atau Wi-Fi rumah) |
|
Seek |
Lompat ke posisi mana pun di bawah 300 ms di jaringan lokal |
|
API baca |
p95 di bawah 100 ms untuk endpoint daftar dan detail, di luar upload |
|
Ringan |
Server Rust idle di bawah 100 MB RAM; seluruh stack (server + PostgreSQL) jalan nyaman di laptop 8 GB |
|
Halaman pertama |
WASM + JS awal di bawah 600 KB terkompresi; Lighthouse Performance mobile minimal 80. Angka ini dicek ulang di tahap 1, karena app WASM lebih berat dari JS biasa |
|
Pemrosesan upload |
Lagu 5 menit siap diputar dalam 60 detik setelah file selesai terkirim |
|
Kontinuitas |
Ganti halaman, buka dialog, dan refresh data nggak pernah menghentikan audio |
|
Aksesibilitas |
WCAG 2.2 level AA: kontras teks minimal 4,5:1, cincin fokus amber 2px, target sentuh 44 x 44 px, semua aksi bisa pakai keyboard, tahan zoom 200% |
|
Gerak |
Ikut prefers-reduced-motion: semua transisi jadi fade 120 ms |
|
Keamanan |
Semua aksi tulis wajib login dan cek pemilik; Argon2id; rahasia hanya di environment; rate limit di login, daftar, dan upload |
|
Privasi |
Upload default pribadi. Lagu dan playlist pribadi nggak pernah muncul di cari, beranda, atau profil orang lain |
|
Lokal dulu |
Jalan tanpa internet setelah dependensi terpasang; nggak ada panggilan ke layanan pihak ketiga |
|
Portabel |
Jalan di Windows, macOS, dan Linux untuk pengembangan; VPS Linux untuk hosting |
|
Browser |
Dua versi terakhir Chrome, Edge, Firefox, dan Safari, termasuk Safari iOS (semuanya mendukung WebAssembly) |
|
Bahasa |
Teks app dalam bahasa Indonesia santai, sesuai desain |
|
Keandalan |
Upload yang gagal diproses bisa diulang tanpa upload ulang file; job nggak hilang kalau server restart |
## Metrik sukses dan kriteria selesai
Nada dipakai sendiri dan lingkaran dekat dulu, jadi metriknya mengukur apakah app enak dan stabil, bukan pertumbuhan. Semua diambil dari event putar, skip, dan suka yang dikirim app ke database lokal.
|
Metrik |
Cara ukur |
Target awal |
|
Gagal putar |
Event putar yang berakhir error dibagi semua event putar |
Di bawah 1% |
|
Upload berhasil |
Upload yang sampai status siap dibagi upload yang dimulai, di luar format yang ditolak |
Minimal 95% |
|
Putar dari 2 ketukan |
Putar yang dimulai dari quick picks, rak beranda, atau hasil cari |
Minimal 50% dari semua putar |
|
Kesehatan teknis |
Bug kritis terbuka (keamanan, data hilang, audio berhenti) |
0 saat MVP dinyatakan selesai |
### MVP selesai kalau
- 
Semua fitur berlabel MVP jalan di desktop (lebar 1280 px) dan mobile (lebar 390 px), sesuai layar desain.
- 
Lagu tetap jalan saat pindah ke tiap halaman utama, buka dan tutup dialog, dan buka player penuh.
- 
Pengguna yang belum login atau bukan pemilik dapat 401 atau 403 di semua endpoint tulis, dicek dengan tes otomatis per endpoint.
- 
Tidak ada rahasia di repo baru dan riwayatnya; gitleaks jalan di CI. Password MongoDB dan kunci Google lama sudah dicabut di penyedianya.
- 
Upload MP3, M4A, FLAC, WAV, dan OGG sampai 100 MB berhasil diproses; file palsu (bukan audio) ditolak.
- 
Seek dan lanjut putar jalan di Chrome, Firefox, dan Safari iOS (HTTP Range).
- 
Tombol media keyboard dan kontrol lock screen HP bisa putar, jeda, dan ganti lagu.
- 
Pintasan keyboard inti jalan, dan ? menampilkan daftarnya.
- 
Lighthouse Accessibility minimal 95 di Beranda, Cari, Playlist, dan Upload.
- 
```
cargo test, tes frontend, dan tes end-to-end alur 1 sampai 5 lulus di CI.
- 
Laptop baru bisa menjalankan app lengkap dengan mengikuti README dalam 15 menit (di luar waktu kompilasi pertama Rust).
## Di luar cakupan
- 
App desktop dan mobile native. Dioxus memungkinkan itu nanti dari kode yang sama, tapi MVP cuma versi web; HP pakai PWA yang sama, dibuka lewat jaringan lokal atau VPS.
- 
Hosting publik, domain, dan CDN. Hosting nanti di VPS pribadi.
- 
Langganan berbayar, iklan, atau pembayaran apa pun.
- 
Katalog lagu berlisensi. Isi Nada hanya dari upload pengguna.
- 
Fitur sosial seperti komentar, feed, atau chat. Podcast, video, dan radio.
- 
Rekomendasi berbasis machine learning.
- 
Memindahkan data dari app lama. Nada mulai dari database kosong.
- 
Backend Python. Itu dokumen terpisah.
## Risiko
|
Risiko |
Dampak |
Mitigasi |
|
Kurva belajar Rust (ownership, async, lifetime) |
Tahap 1 lebih lama dari perkiraan |
Mulai dari crate yang matang dan banyak contoh (Axum, sqlx); fitur kecil dulu; pola handler-service-repo yang sama di semua modul |
|
Kompilasi Rust lambat |
Siklus ubah-coba terasa berat |
Workspace dipecah per crate, cargo watch atau bacon, sqlx mode offline; di frontend, hot reload 
```
dx serve untuk perubahan rsx dan CSS |
|
Ekosistem Dioxus jauh lebih kecil dari React |
Komponen siap pakai sedikit, contoh dan jawaban di internet lebih jarang |
Pakai komponen dasar Dioxus dan bikin sisanya sendiri dengan token desain Nada; kunci versi Dioxus dan naik versi mayor dengan sengaja, karena API-nya masih sering berubah |
|
Gestur dan drag and drop dibuat sendiri |
Swipe player, tarik untuk tutup, dan urut ulang playlist makan waktu lebih lama |
Satu modul gestur kecil di atas pointer event; dicoba di spike awal tahap 1 di HP sungguhan sebelum layar lain dibangun |
|
Ukuran WASM besar |
Buka pertama terasa lambat di HP |
Build release dengan optimasi ukuran dan wasm-opt, kompresi brotli di Caddy, cache service worker; ukur sejak tahap 1 |
|
API browser lewat web-sys (audio, Media Session, upload dengan progres) |
Lebih banyak kode perekat; sebagian API seperti Media Session ditandai belum stabil di web-sys |
Semua akses browser dikumpulkan di satu modul AudioEngine dan satu modul platform; kalau web-sys kurang, pakai JS kecil lewat eval |
|
Pengguna upload lagu berhak cipta sebagai publik |
Masalah hukum kalau nanti di VPS bisa diakses orang lain |
Upload default pribadi; publik butuh centang pernyataan hak milik; admin bisa sembunyikan lagu |
|
Rahasia lama sudah bocor |
Database lama dan akun Google bisa dipakai orang lain |
Cabut dan ganti di penyedianya sebelum mulai; gitleaks di CI |
|
Safari iOS membatasi audio di PWA |
Putar di latar belakang bisa nggak konsisten |
Uji di iPhone sungguhan sejak tahap 2; Media Session dipasang sejak awal |
|
ffmpeg harus terpasang di mesin |
Pemrosesan upload gagal di laptop baru |
Server cek ffmpeg dan ffprobe saat start dan menolak jalan dengan pesan jelas; README dan Docker image sudah berisi ffmpeg |
|
Cakupan desain besar (38 layar) |
MVP molor |
Ikuti 5 tahap build di SDD; fitur Rilis 2 nggak dikerjakan sebelum kriteria MVP tercentang |
## Keputusan
### Sudah diputuskan Stunob (11 Desember 2026)
|
Hal |
Keputusan |
|
Bahasa backend |
Rust, bukan Python |
|
Frontend |
Dioxus, versi web dulu (WASM di browser); desktop atau mobile dari kode yang sama bisa menyusul |
|
Tempat jalan |
Lokal di laptop dulu; kalau dihosting, di VPS pribadi |
|
Visibilitas upload |
Default pribadi |
|
Data app lama |
Nggak dipindah, mulai dari kosong |
|
Domain |
Belum perlu |
### Masih terbuka
- 
Akses dari HP saat masih lokal: lewat IP laptop di Wi-Fi yang sama (perlu HTTPS lokal supaya PWA dan Media Session penuh di HP), atau tunggu VPS.
- 
Pendaftaran akun: bebas siapa saja, atau hanya lewat undangan dari admin. Saran: undangan, karena ini app pribadi.
- 
Versi desktop atau mobile Dioxus: kapan mulai, dan apakah audio di sana tetap lewat webview atau pakai pemutar native. Ini setelah MVP web selesai.
## Referensi
- 
Desain Nada: 15 layar desktop, 23 layar mobile, papan alur, gestur, keyboard, pola yang ditiru, dan arsitektur.
- 
PRD dan SDD Nada versi Python, sebagai sumber isi fitur. Dokumen ini nggak mengubah keduanya.
- 
Repo lama github.com/mgalihpp/music_player, dicek 11 Desember 2026.
- 
SDD Nada (versi Rust): rancangan teknis yang menurunkan PRD ini jadi arsitektur, database, dan API.
