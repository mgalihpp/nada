# Credits

## Gambar

- `crates/web/public/images/login-hero.webp`: foto "Sunset over a serene mountain lake" oleh
  Marc Wieland (https://unsplash.com/@mawiswiss), dari Unsplash:
  https://unsplash.com/photos/sunset-over-a-serene-mountain-lake-1Kcgpq1ap9E. Lisensi Unsplash
  (https://unsplash.com/license): gratis dipakai, termasuk komersial, tanpa wajib atribusi;
  nggak boleh dijual ulang apa adanya. Diperkecil ke lebar 1600 px dan dikonversi ke WebP.
- `crates/web/public/icons/*`: logo Nada "Gelombang", dibuat khusus untuk Nada.

## Lagu katalog (batch 1)

Diimpor ke server Nada dengan `scripts/import-catalog.py` dari `scripts/catalog/batch-01.tsv`.
Audio dan sampul berasal dari Internet Archive. Lisensi NC melarang pemakaian komersial, SA
mewajibkan turunannya memakai lisensi yang sama.

| Lagu | Artis | Rilis | Lisensi | Sumber |
|---|---|---|---|---|
| Senja Menggila, Zamrud Khatulistiwa | White Shoes & The Couples Company | Yes No Wave 031 | CC BY-NC-SA 3.0 | https://archive.org/details/yesno031 |
| Empat Satu | Frau | Yes No Wave 073 | CC BY-NC 3.0 | https://archive.org/details/yesno073 |
| Mesin Penenun Hujan | Frau | Yes No Wave 042 | CC BY-NC-SA 3.0 | https://archive.org/details/yesno-042 |
| Dansa Akhir Pekan, Ku Nobatkan Jadi Fantasi | The Upstairs | Yes No Wave 016 | CC BY-NC-SA 3.0 | https://archive.org/details/yesno16 |
| Kabut, Ode Buat Kota | Bangkutaman | Yes No Wave 038 | CC BY-NC-SA 3.0 | https://archive.org/details/yesno038 |
| Bandung Bergoyang Lagi | Barakatak | Yes No Wave 094 | CC BY-NC 4.0 | https://archive.org/details/yesno094 |
| Teenage Love and Broken Heart | Goodnight Electric | Free Singles Club | CC BY-NC-SA 3.0 | https://archive.org/details/freesinglesclub |
| Song of Sabdatama | Jogja Hip Hop Foundation | Free Singles Club | CC BY-NC-SA 3.0 | https://archive.org/details/freesinglesclub |
| Humba Sumba | Bottlesmoker | Yes No Wave 084 | CC BY-NC 3.0 | https://archive.org/details/yesno084 |
| Cerebro | Sigmun | Yes No Wave 068 | CC BY-NC 3.0 | https://archive.org/details/yesno068 |
| Go On | Cause | Hujan! Rekords 026 | CC BY-NC-SA 3.0 | https://archive.org/details/hujan026 |
| Love Letter | Afternoon Talk | Hujan! Rekords 023 | CC BY-NC-SA 3.0 | https://archive.org/details/hujan023 |
| Kupandang Langit (feat. Frau & Lintang Radittya), Taman Bunga Plantungan (feat. Kroncongan Agawe Santoso) | Dialita | Yes No Wave 083 | CC BY-NC 3.0 | https://archive.org/details/yesno083 |
| Luk Lak Wamena Nen | Asep Nayak | Yes No Wave 103 | CC BY 4.0 | https://archive.org/details/yesno103 |
| Yakoezi | Humdrm | Ongaku No Michi 115 | CC BY 3.0 | https://archive.org/details/onmp115 |
| Nocturne Op. 9 No. 1 | Frédéric Chopin, rekaman Musopen | The Complete Chopin Collection | CC0 1.0 | https://archive.org/details/musopen-chopin |

Foto artis dari Wikimedia Commons. Artis lain memakai sampul albumnya sebagai foto.

- White Shoes & The Couples Company: "White Shoes and The Couples Company performing live at We
  Are Pop vol. 7" oleh Arri zoso, domain publik.
- The Upstairs: "Jimi Multhazam" (vokalis The Upstairs) oleh Aan Shutter, CC BY-SA 4.0.
- Bottlesmoker: "Bottlesmoker performed at Malang 01" oleh Yassiramry, CC BY-SA 4.0.
- Frédéric Chopin: foto oleh Louis-Auguste Bisson (1849), domain publik.

## Font

- Plus Jakarta Sans (`crates/web/assets/fonts`), SIL Open Font License 1.1.

Mau ganti foto login? Taruh filenya di `crates/web/public/images/`, ubah `HERO_IMAGE` di
`crates/web/src/ui/a_auth.rs`, lalu catat sumber dan lisensinya di sini.
