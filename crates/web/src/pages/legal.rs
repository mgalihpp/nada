//! Kebijakan Privasi, Ketentuan Layanan and Kredit. Public pages that share one frame: a top
//! bar, tabs between the three documents, the table of contents on the left (desktop) or in
//! a fold-out (mobile), and numbered sections.

use dioxus::prelude::*;

use crate::platform::dom;
use crate::routes::Route;
use crate::session::{use_session, Auth};
use crate::ui::page::Logo;

/// Date shown under the title of the privacy policy and the terms.
const EFFECTIVE: &str = "13 Desember 2026";

#[derive(Clone, Copy, PartialEq)]
enum Doc {
    Privacy,
    Terms,
    Credits,
}

impl Doc {
    const ALL: [Doc; 3] = [Doc::Privacy, Doc::Terms, Doc::Credits];

    fn label(self) -> &'static str {
        match self {
            Doc::Privacy => "Kebijakan Privasi",
            Doc::Terms => "Ketentuan Layanan",
            Doc::Credits => "Kredit",
        }
    }

    fn route(self) -> Route {
        match self {
            Doc::Privacy => Route::Privacy {},
            Doc::Terms => Route::Terms {},
            Doc::Credits => Route::Credits {},
        }
    }
}

/// One piece of a section body.
#[derive(PartialEq)]
enum Block {
    P(&'static str),
    List(&'static [&'static str]),
}

#[derive(PartialEq)]
struct Section {
    id: &'static str,
    title: &'static str,
    body: &'static [Block],
}

#[component]
fn LegalFrame(doc: Doc, intro: String, toc: Vec<(&'static str, &'static str)>, children: Element) -> Element {
    let session = use_session();
    let title = doc.label();
    use_effect(move || dom::set_title(&format!("{title} | Nada")));
    let authed = matches!(*session.auth.read(), Auth::Authed(_));
    let updated = if doc == Doc::Credits { None } else { Some(EFFECTIVE) };
    rsx! {
        div { id: "legal", class: "h-full overflow-y-auto bg-bg text-ink",
            header { class: "sticky top-0 z-10 border-b border-line bg-bg/90 backdrop-blur",
                div { class: "mx-auto flex h-16 max-w-[1120px] items-center justify-between gap-4 px-4 lg:px-8",
                    Link { to: if authed { Route::Home {} } else { Route::Welcome {} }, "aria-label": "Nada, ke halaman awal", Logo {} }
                    if authed {
                        Link { to: Route::Home {}, class: "press inline-flex h-10 items-center rounded-full border border-line px-4 text-14 font-bold hover:bg-surface-2", "Ke Beranda" }
                    } else {
                        Link { to: Route::Login { next: String::new() }, class: "press inline-flex h-10 items-center rounded-full bg-amber px-5 text-14 font-bold text-night hover:brightness-105", "Masuk" }
                    }
                }
            }
            main { class: "mx-auto max-w-[1120px] px-4 pt-6 pb-16 lg:px-8 lg:pt-12 lg:pb-24",
                nav { class: "no-scrollbar -mx-4 flex gap-2 overflow-x-auto px-4 pb-1 lg:mx-0 lg:px-0", "aria-label": "Dokumen",
                    for d in Doc::ALL {
                        Link {
                            key: "{d.label()}",
                            to: d.route(),
                            class: if d == doc { "flex h-9 flex-none items-center rounded-full bg-inverse px-4 text-14 font-bold text-on-inverse" } else { "flex h-9 flex-none items-center rounded-full bg-surface-2 px-4 text-14 font-semibold text-ink-2 hover:text-ink" },
                            "aria-current": (d == doc).then_some("page"),
                            "{d.label()}"
                        }
                    }
                }
                div { class: "mt-10 lg:mt-14 lg:grid lg:grid-cols-[220px_minmax(0,1fr)] lg:gap-16",
                    aside { class: "hidden lg:block",
                        div { class: "sticky top-28",
                            p { class: "text-12 font-bold tracking-[.08em] text-ink-3", "DI HALAMAN INI" }
                            Toc { toc: toc.clone(), class: "mt-3" }
                        }
                    }
                    article { class: "min-w-0 max-w-[700px]",
                        p { class: "text-12 font-bold tracking-[.08em] text-amber", "NADA" }
                        h1 { class: "mt-2 text-[calc(2.25rem*var(--text-scale))] leading-[1.08] font-extrabold tracking-[-0.025em] lg:text-56", "{title}" }
                        if let Some(date) = updated {
                            p { class: "mt-4 text-13 text-ink-2", "Berlaku mulai {date}" }
                        }
                        p { class: "mt-6 text-16 leading-7 text-ink-2", "{intro}" }
                        details { class: "group mt-8 rounded-[14px] bg-surface-1 lg:hidden",
                            summary { class: "flex h-12 cursor-pointer list-none items-center justify-between px-4 text-15 font-bold [&::-webkit-details-marker]:hidden",
                                "Daftar isi"
                                span { class: "text-ink-3 transition-transform group-open:rotate-180", "aria-hidden": "true", "▾" }
                            }
                            Toc { toc: toc.clone(), class: "px-2 pb-3" }
                        }
                        div { class: "mt-10 flex flex-col gap-12 lg:mt-12", {children} }
                    }
                }
            }
            footer { class: "border-t border-line",
                div { class: "mx-auto flex max-w-[1120px] flex-col gap-3 px-4 py-8 text-13 text-ink-3 lg:flex-row lg:items-center lg:justify-between lg:px-8",
                    span { "© 2026 Nada. Dibuat untuk dengerin dan berbagi musik bareng teman." }
                    nav { class: "flex flex-wrap gap-x-5 gap-y-2", "aria-label": "Dokumen lain",
                        for d in Doc::ALL {
                            Link { key: "{d.label()}", to: d.route(), class: "hover:text-ink", "{d.label()}" }
                        }
                    }
                }
            }
        }
    }
}

/// Numbered list of section links. Scrolls by script, so the URL stays a plain route.
#[component]
fn Toc(toc: Vec<(&'static str, &'static str)>, #[props(default)] class: String) -> Element {
    rsx! {
        ol { class: "flex flex-col {class}",
            for (i, (id, title)) in toc.into_iter().enumerate() {
                li { key: "{id}",
                    button {
                        r#type: "button",
                        class: "flex w-full gap-3 rounded-8 px-2 py-1.5 text-left text-14 leading-5 text-ink-2 hover:bg-surface-2 hover:text-ink",
                        onclick: move |_| dom::scroll_to(id),
                        span { class: "w-5 flex-none tabular-nums text-ink-3", "{i + 1}." }
                        span { "{title}" }
                    }
                }
            }
        }
    }
}

/// Section heading with its number, plus the anchor the table of contents scrolls to.
#[component]
fn SectionHead(n: usize, id: &'static str, title: &'static str) -> Element {
    rsx! {
        h2 { id: "{id}", class: "flex scroll-mt-24 items-baseline gap-3 text-22 leading-tight font-extrabold tracking-tight lg:text-24",
            span { class: "tabular-nums text-amber", "{n}." }
            "{title}"
        }
    }
}

#[component]
fn Sections(sections: &'static [Section]) -> Element {
    rsx! {
        for (i, s) in sections.iter().enumerate() {
            section { key: "{s.id}", class: "flex flex-col gap-4",
                SectionHead { n: i + 1, id: s.id, title: s.title }
                for (j, b) in s.body.iter().enumerate() {
                    match b {
                        Block::P(text) => rsx! { p { key: "{j}", class: "text-16 leading-7 text-ink-2", "{text}" } },
                        Block::List(items) => rsx! {
                            ul { key: "{j}", class: "flex flex-col gap-2.5 pl-1",
                                for item in items.iter() {
                                    li { class: "flex gap-3 text-16 leading-7 text-ink-2",
                                        span { class: "mt-[11px] size-1.5 flex-none rounded-full bg-amber", "aria-hidden": "true" }
                                        span { "{item}" }
                                    }
                                }
                            }
                        },
                    }
                }
            }
        }
    }
}

fn toc_of(sections: &'static [Section]) -> Vec<(&'static str, &'static str)> {
    sections.iter().map(|s| (s.id, s.title)).collect()
}

const PRIVACY: &[Section] = &[
    Section {
        id: "tentang",
        title: "Tentang kebijakan ini",
        body: &[
            Block::P("Kebijakan ini menjelaskan data apa yang disimpan Nada saat kamu memakainya, untuk apa data itu dipakai, siapa yang bisa melihatnya, dan apa yang bisa kamu atur sendiri."),
            Block::P("\"Kami\" di sini berarti pengelola server Nada yang kamu pakai. Nada bisa dijalankan sendiri oleh siapa pun, jadi data kamu disimpan di server milik pengelola tersebut, bukan di layanan pihak lain."),
        ],
    },
    Section {
        id: "data-disimpan",
        title: "Data yang kami simpan",
        body: &[
            Block::P("Kami hanya menyimpan data yang dibutuhkan supaya Nada bisa jalan:"),
            Block::List(&[
                "Akun: email, username, nama tampilan, foto profil dan bio kalau kamu isi. Kata sandi disimpan sebagai hash Argon2, bukan teks aslinya.",
                "Konten yang kamu unggah: file audio, sampul, judul, nama artis, album, lirik dan info lain yang kamu tulis.",
                "Aktivitas mendengar: lagu yang diputar, kapan, sampai detik ke berapa, dan apakah dilewati atau didengar sampai habis. Juga lagu yang kamu suka, playlist, artis dan pengguna yang kamu ikuti, serta pencarian terakhir.",
                "Status pemutar: antrean dan posisi lagu terakhir, supaya kamu bisa lanjut dengar di perangkat lain.",
                "Sesi masuk: token sesi yang disimpan dalam bentuk hash, beserta nama browser atau perangkat (user agent) yang dipakai.",
                "Pengaturan: tema, ukuran teks, crossfade, kualitas streaming dan pilihan lain di halaman Pengaturan.",
            ]),
        ],
    },
    Section {
        id: "perangkat",
        title: "Data di perangkat kamu",
        body: &[
            Block::P("Nada memakai satu cookie, nada_refresh, supaya kamu tetap masuk. Cookie ini HttpOnly, jadi tidak bisa dibaca skrip di halaman, dan hanya dikirim ke alamat login Nada."),
            Block::P("Pengaturan tampilan dan sebagian data pemutar juga disimpan di penyimpanan lokal browser, dan service worker menyimpan berkas aplikasi supaya Nada cepat dibuka. Kami tidak memakai cookie iklan, piksel pelacak, atau analitik pihak ketiga."),
        ],
    },
    Section {
        id: "pemakaian",
        title: "Cara kami memakai data",
        body: &[
            Block::List(&[
                "Membuat dan menjaga akun kamu, termasuk masuk, keluar dan atur ulang kata sandi.",
                "Memutar lagu, menyimpan antrean dan melanjutkan dari posisi terakhir.",
                "Menyusun beranda kamu, seperti lagu yang sering kamu putar, rilisan baru dan lagu yang mirip.",
                "Menjaga keamanan, misalnya mendeteksi sesi yang dicuri dan mencegah penyalahgunaan.",
            ]),
            Block::P("Kami tidak menjual data kamu dan tidak memakainya untuk iklan."),
        ],
    },
    Section {
        id: "siapa-melihat",
        title: "Siapa yang bisa melihat data kamu",
        body: &[
            Block::List(&[
                "Pengguna lain bisa melihat profil kamu: username, nama tampilan, foto profil, bio, serta playlist dan lagu yang kamu buat Publik.",
                "Lagu dan playlist Pribadi hanya bisa dilihat oleh kamu. Yang Unlisted tidak muncul di pencarian, tapi bisa dibuka siapa saja yang punya link-nya.",
                "Admin server bisa melihat data akun dan konten untuk mengelola layanan dan menangani laporan.",
            ]),
            Block::P("Kami tidak membagikan data kamu ke pihak lain, kecuali kalau diwajibkan oleh hukum."),
        ],
    },
    Section {
        id: "kendali",
        title: "Hal yang bisa kamu atur",
        body: &[
            Block::List(&[
                "Ubah nama tampilan, foto profil, bio dan kata sandi kapan saja.",
                "Nyalakan Sesi pribadi di Pengaturan supaya lagu yang kamu putar tidak dicatat di riwayat.",
                "Atur visibilitas setiap lagu dan playlist, atau hapus lagu yang kamu unggah.",
                "Minta salinan atau penghapusan akun lewat admin server. Saat akun dihapus, data aktivitas, playlist dan sesi kamu ikut terhapus.",
            ]),
        ],
    },
    Section {
        id: "keamanan",
        title: "Penyimpanan dan keamanan",
        body: &[
            Block::P("Data disimpan di database dan penyimpanan file server Nada. File audio dan gambar hanya bisa diambil lewat link bertanda tangan yang kedaluwarsa. Kata sandi dan token sesi tidak pernah disimpan dalam bentuk aslinya."),
            Block::P("Tidak ada sistem yang aman sepenuhnya. Pakai kata sandi yang kuat dan tidak dipakai di layanan lain, lalu keluar dari perangkat yang bukan milikmu."),
        ],
    },
    Section {
        id: "usia",
        title: "Pengguna di bawah umur",
        body: &[Block::P("Nada tidak ditujukan untuk anak di bawah 13 tahun. Kalau kamu tahu ada akun milik anak di bawah umur itu, hubungi admin supaya akunnya bisa dihapus.")],
    },
    Section {
        id: "perubahan",
        title: "Perubahan kebijakan",
        body: &[Block::P("Kalau kebijakan ini berubah, kami perbarui tanggal di atas. Untuk perubahan besar, kami beri tahu lewat aplikasi sebelum perubahan berlaku.")],
    },
    Section {
        id: "kontak",
        title: "Hubungi kami",
        body: &[Block::P("Punya pertanyaan soal data kamu? Hubungi admin server Nada yang kamu pakai. Biasanya dia juga yang memberi kamu kode undangan.")],
    },
];

const TERMS: &[Section] = &[
    Section {
        id: "persetujuan",
        title: "Menerima ketentuan",
        body: &[
            Block::P("Ketentuan ini mengatur pemakaian Nada, aplikasi untuk mendengar dan berbagi musik. Dengan membuat akun atau masuk, kamu setuju dengan ketentuan ini dan dengan Kebijakan Privasi Nada."),
            Block::P("Kalau kamu tidak setuju, jangan memakai Nada."),
        ],
    },
    Section {
        id: "akun",
        title: "Akun kamu",
        body: &[
            Block::List(&[
                "Kamu harus berusia minimal 13 tahun.",
                "Isi data akun dengan benar, dan satu akun dipakai satu orang.",
                "Jaga kerahasiaan kata sandi kamu. Kamu bertanggung jawab atas semua aktivitas di akun kamu.",
                "Kalau server memakai kode undangan, kode itu hanya untuk orang yang diundang.",
            ]),
        ],
    },
    Section {
        id: "konten",
        title: "Konten yang kamu unggah",
        body: &[
            Block::P("Lagu, sampul, lirik dan konten lain yang kamu unggah tetap milik kamu atau pemilik haknya. Kamu menjamin bahwa kamu berhak mengunggah dan membagikannya."),
            Block::P("Dengan mengunggah, kamu memberi Nada izin untuk menyimpan, mengubah format, membuat pratinjau dan menampilkan konten itu sesuai visibilitas yang kamu pilih. Izin ini berakhir saat kontennya kamu hapus."),
        ],
    },
    Section {
        id: "larangan",
        title: "Hal yang tidak boleh dilakukan",
        body: &[
            Block::List(&[
                "Mengunggah lagu atau gambar yang melanggar hak cipta orang lain.",
                "Mengunggah konten yang melanggar hukum, berisi kebencian, kekerasan seksual, atau data pribadi orang lain tanpa izin.",
                "Mengunggah file berbahaya atau mencoba membobol, membebani, atau mengganggu server.",
                "Mengambil konten secara massal dengan skrip, atau mengakses akun orang lain.",
                "Memakai Nada untuk spam atau penipuan.",
            ]),
        ],
    },
    Section {
        id: "hak-cipta",
        title: "Hak cipta dan laporan",
        body: &[
            Block::P("Kalau kamu menemukan konten yang melanggar hak cipta kamu atau ketentuan ini, laporkan ke admin server beserta link kontennya. Admin bisa menurunkan konten tersebut dan menonaktifkan akun yang berulang kali melanggar."),
        ],
    },
    Section {
        id: "katalog",
        title: "Katalog dan lisensi pihak ketiga",
        body: &[
            Block::P("Sebagian lagu di katalog Nada berasal dari musisi yang merilisnya dengan lisensi Creative Commons. Lagu-lagu itu boleh didengar di Nada sesuai lisensinya. Sebagian besar melarang pemakaian komersial. Daftar lengkap sumber dan lisensinya ada di halaman Kredit."),
        ],
    },
    Section {
        id: "layanan",
        title: "Layanan apa adanya",
        body: &[
            Block::P("Nada disediakan apa adanya. Kami berusaha menjaga layanan tetap jalan dan data tetap aman, tapi tidak menjamin Nada selalu tersedia, bebas galat, atau tidak pernah kehilangan data. Simpan salinan lagu kamu sendiri."),
            Block::P("Sejauh diizinkan hukum, pengelola Nada tidak bertanggung jawab atas kerugian tidak langsung yang timbul dari pemakaian Nada."),
        ],
    },
    Section {
        id: "penghentian",
        title: "Penghentian akun",
        body: &[
            Block::P("Kamu bisa berhenti memakai Nada kapan saja dan meminta admin menghapus akun kamu. Admin bisa menonaktifkan akun yang melanggar ketentuan ini, dengan atau tanpa pemberitahuan lebih dulu."),
        ],
    },
    Section {
        id: "perubahan",
        title: "Perubahan ketentuan",
        body: &[Block::P("Ketentuan ini bisa diperbarui. Tanggal di atas menunjukkan versi terbaru. Kalau kamu tetap memakai Nada setelah ketentuan berubah, berarti kamu setuju dengan versi barunya.")],
    },
    Section {
        id: "hukum",
        title: "Hukum yang berlaku",
        body: &[Block::P("Ketentuan ini tunduk pada hukum Republik Indonesia.")],
    },
    Section {
        id: "kontak",
        title: "Hubungi kami",
        body: &[Block::P("Ada pertanyaan soal ketentuan ini? Hubungi admin server Nada yang kamu pakai.")],
    },
];

#[component]
pub fn PrivacyPage() -> Element {
    rsx! {
        LegalFrame {
            doc: Doc::Privacy,
            intro: "Privasi kamu penting. Ringkasnya: kami menyimpan data yang perlu supaya Nada jalan, tidak menjualnya, dan tidak memasang pelacak iklan.",
            toc: toc_of(PRIVACY),
            Sections { sections: PRIVACY }
        }
    }
}

#[component]
pub fn TermsPage() -> Element {
    rsx! {
        LegalFrame {
            doc: Doc::Terms,
            intro: "Aturan main memakai Nada: apa yang jadi tanggung jawab kamu, apa yang jadi tanggung jawab kami, dan apa yang tidak boleh dilakukan.",
            toc: toc_of(TERMS),
            Sections { sections: TERMS }
        }
    }
}

/// A song of the catalog: title, artist, release, license, source.
struct Song(&'static str, &'static str, &'static str, &'static str, &'static str);

const SONGS: &[Song] = &[
    Song("Senja Menggila, Zamrud Khatulistiwa", "White Shoes & The Couples Company", "Yes No Wave 031", "CC BY-NC-SA 3.0", "https://archive.org/details/yesno031"),
    Song("Empat Satu", "Frau", "Yes No Wave 073", "CC BY-NC 3.0", "https://archive.org/details/yesno073"),
    Song("Mesin Penenun Hujan", "Frau", "Yes No Wave 042", "CC BY-NC-SA 3.0", "https://archive.org/details/yesno-042"),
    Song("Dansa Akhir Pekan, Ku Nobatkan Jadi Fantasi", "The Upstairs", "Yes No Wave 016", "CC BY-NC-SA 3.0", "https://archive.org/details/yesno16"),
    Song("Kabut, Ode Buat Kota", "Bangkutaman", "Yes No Wave 038", "CC BY-NC-SA 3.0", "https://archive.org/details/yesno038"),
    Song("Bandung Bergoyang Lagi", "Barakatak", "Yes No Wave 094", "CC BY-NC 4.0", "https://archive.org/details/yesno094"),
    Song("Teenage Love and Broken Heart", "Goodnight Electric", "Free Singles Club", "CC BY-NC-SA 3.0", "https://archive.org/details/freesinglesclub"),
    Song("Song of Sabdatama", "Jogja Hip Hop Foundation", "Free Singles Club", "CC BY-NC-SA 3.0", "https://archive.org/details/freesinglesclub"),
    Song("Humba Sumba", "Bottlesmoker", "Yes No Wave 084", "CC BY-NC 3.0", "https://archive.org/details/yesno084"),
    Song("Cerebro", "Sigmun", "Yes No Wave 068", "CC BY-NC 3.0", "https://archive.org/details/yesno068"),
    Song("Go On", "Cause", "Hujan! Rekords 026", "CC BY-NC-SA 3.0", "https://archive.org/details/hujan026"),
    Song("Love Letter", "Afternoon Talk", "Hujan! Rekords 023", "CC BY-NC-SA 3.0", "https://archive.org/details/hujan023"),
    Song("Kupandang Langit, Taman Bunga Plantungan", "Dialita", "Yes No Wave 083", "CC BY-NC 3.0", "https://archive.org/details/yesno083"),
    Song("Luk Lak Wamena Nen", "Asep Nayak", "Yes No Wave 103", "CC BY 4.0", "https://archive.org/details/yesno103"),
    Song("Yakoezi", "Humdrm", "Ongaku No Michi 115", "CC BY 3.0", "https://archive.org/details/onmp115"),
    Song("Nocturne Op. 9 No. 1", "Frédéric Chopin, rekaman Musopen", "The Complete Chopin Collection", "CC0 1.0", "https://archive.org/details/musopen-chopin"),
];

/// Anything else credited: what, by whom, license.
#[derive(PartialEq)]
struct Credit(&'static str, &'static str, &'static str);

const IMAGES: &[Credit] = &[
    Credit("Foto halaman masuk", "\"Sunset over a serene mountain lake\" oleh Marc Wieland, dari Unsplash", "Lisensi Unsplash"),
    Credit("Logo dan ikon Nada", "Logo \"Gelombang\", dibuat khusus untuk Nada", "Milik Nada"),
    Credit("White Shoes & The Couples Company", "Foto panggung di We Are Pop vol. 7 oleh Arri zoso, Wikimedia Commons", "Domain publik"),
    Credit("The Upstairs", "\"Jimi Multhazam\" oleh Aan Shutter, Wikimedia Commons", "CC BY-SA 4.0"),
    Credit("Bottlesmoker", "\"Bottlesmoker performed at Malang 01\" oleh Yassiramry, Wikimedia Commons", "CC BY-SA 4.0"),
    Credit("Frédéric Chopin", "Foto oleh Louis-Auguste Bisson (1849), Wikimedia Commons", "Domain publik"),
];

const SOFTWARE: &[Credit] = &[
    Credit("Plus Jakarta Sans", "Huruf utama aplikasi", "SIL Open Font License 1.1"),
    Credit("Rust", "Bahasa pemrograman server dan aplikasi web", "MIT / Apache-2.0"),
    Credit("Dioxus", "Kerangka antarmuka aplikasi web", "MIT / Apache-2.0"),
    Credit("Axum dan Tokio", "Server HTTP", "MIT"),
    Credit("SQLx dan PostgreSQL", "Database", "MIT / Apache-2.0, PostgreSQL License"),
    Credit("Tailwind CSS", "Gaya tampilan", "MIT"),
    Credit("FFmpeg", "Pengolahan audio", "LGPL / GPL"),
];

const CREDIT_TOC: [(&str, &str); 3] = [("lagu", "Lagu di katalog"), ("gambar", "Foto dan gambar"), ("perangkat-lunak", "Huruf dan perangkat lunak")];

#[component]
fn CreditList(items: &'static [Credit]) -> Element {
    rsx! {
        ul { class: "flex flex-col border-t border-line",
            for Credit(what, by, license) in items.iter() {
                li { key: "{what}", class: "flex flex-col gap-1 border-b border-line py-4 sm:flex-row sm:items-baseline sm:justify-between sm:gap-6",
                    span { class: "flex min-w-0 flex-col gap-0.5",
                        span { class: "text-15 font-bold text-ink", "{what}" }
                        span { class: "text-14 leading-6 text-ink-2", "{by}" }
                    }
                    span { class: "flex-none text-13 font-semibold text-ink-3", "{license}" }
                }
            }
        }
    }
}

#[component]
pub fn CreditsPage() -> Element {
    rsx! {
        LegalFrame {
            doc: Doc::Credits,
            intro: "Nada berdiri di atas karya banyak orang. Terima kasih untuk musisi, fotografer, desainer huruf dan pembuat perangkat lunak terbuka berikut.",
            toc: CREDIT_TOC.to_vec(),
            section { class: "flex flex-col gap-4",
                SectionHead { n: 1, id: CREDIT_TOC[0].0, title: CREDIT_TOC[0].1 }
                p { class: "text-16 leading-7 text-ink-2",
                    "Audio dan sampulnya berasal dari Internet Archive. Lisensi NC melarang pemakaian komersial, dan SA mewajibkan karya turunannya memakai lisensi yang sama."
                }
                ol { class: "flex flex-col border-t border-line",
                    for (i, Song(title, artist, release, license, url)) in SONGS.iter().enumerate() {
                        li { key: "{i}", class: "grid grid-cols-[28px_minmax(0,1fr)] gap-x-3 border-b border-line py-4 sm:grid-cols-[28px_minmax(0,1fr)_auto] sm:items-center sm:gap-x-6",
                            span { class: "pt-0.5 text-13 tabular-nums text-ink-3 sm:pt-0", "{i + 1}" }
                            span { class: "flex min-w-0 flex-col gap-0.5",
                                span { class: "text-15 font-bold text-ink", "{title}" }
                                span { class: "text-14 text-ink-2", "{artist} · {release}" }
                            }
                            a {
                                class: "col-start-2 mt-2 inline-flex h-7 w-fit items-center rounded-full border border-line px-3 text-12 font-semibold text-ink-2 hover:border-ink-3 hover:text-ink sm:col-start-3 sm:mt-0",
                                href: "{url}",
                                target: "_blank",
                                rel: "noopener noreferrer",
                                title: "Buka sumber di Internet Archive",
                                "{license} ↗"
                            }
                        }
                    }
                }
            }
            section { class: "flex flex-col gap-4",
                SectionHead { n: 2, id: CREDIT_TOC[1].0, title: CREDIT_TOC[1].1 }
                p { class: "text-16 leading-7 text-ink-2", "Artis yang tidak tercantum di sini memakai sampul albumnya sebagai foto." }
                CreditList { items: IMAGES }
            }
            section { class: "flex flex-col gap-4",
                SectionHead { n: 3, id: CREDIT_TOC[2].0, title: CREDIT_TOC[2].1 }
                CreditList { items: SOFTWARE }
            }
        }
    }
}
