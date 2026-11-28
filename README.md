<p align="center">
  <img src="assets/banner.svg" alt="Jeumpa — predictive, concept, decision" width="100%">
</p>

<p align="center">
  <a href="LICENSE"><img alt="lisensi" src="https://img.shields.io/badge/lisensi-Apache--2.0-c9a227?style=flat-square"></a>
  <img alt="status" src="https://img.shields.io/badge/status-rencana-d9a441?style=flat-square">
  <img alt="bahasa" src="https://img.shields.io/badge/inti-Rust-c95221?style=flat-square">
  <img alt="training" src="https://img.shields.io/badge/training-Python-3572A5?style=flat-square">
  <img alt="perangkat" src="https://img.shields.io/badge/CPU%208GB-bisa-3f7d5c?style=flat-square">
  <img alt="jaringan" src="https://img.shields.io/badge/offline-tanpa%20server-1f4d3a?style=flat-square">
</p>

<p align="center">
  <b>Mesin keputusan kecil yang jalan di CPU, offline, tanpa server dan tanpa akun.</b><br>
  Model inti tidak lebih dari 40 juta parameter. Boleh menjawab "saya tidak tahu".
</p>

---

## Apa ini

Jeumpa bukan chatbot. Ia tidak menulis paragraf. Ia menerima keadaan — teks, angka pasar, gambar — lalu menjawab dalam bentuk yang bisa langsung dipakai kode lain: **pilihan, skor, atau probabilitas**, lengkap dengan tingkat keyakinan yang benar-benar bisa dipegang.

Tiga hal yang membedakannya dari proyek "bikin AI sendiri" yang lain:

**Kecil.** Model inti dibatasi 40 juta parameter, dan batas itu dijaga tes, bukan niat baik. Kalau sebuah masalah menuntut lebih, biasanya desainnya yang salah — bukan kurang GPU.

**Jujur.** Ia punya tiga jawaban, bukan dua: ya, tidak, dan *tidak tahu*. Keraguan bukan kegagalan; itu fitur yang membuat sistem ini aman dipakai untuk hal yang menyangkut uang.

**Tanpa infrastruktur.** Tidak ada server yang menyala, tidak ada akun, tidak ada tagihan API. Ia jalan di laptop 8GB, dan nantinya di browser lewat WebAssembly.

> **Status: rencana.** Belum ada implementasi. Lima crate masih kerangka kosong. Semua angka di dokumen ini berasal dari paper dan batasan platform — belum ada yang diukur di mesin sendiri. Baca [catatan kejujuran](#catatan-kejujuran) di bagian akhir.

---

## Kenapa namanya Jeumpa

<img src="assets/jeumpa.jpg" alt="Ilustrasi bunga jeumpa (cempaka)" width="220" align="right">

**Jeumpa** adalah nama Aceh untuk cempaka — *Michelia champaca*, disebut juga *jeumpa kuneng*. Ia bunga identitas Aceh: namanya dikaitkan dengan Kerajaan Jeumpa, lagu *Bungong Jeumpa* memuji keharuman dan keindahannya, dan tariannya dipakai sebagai tarian pembuka di acara adat.

Aku memilih nama ini bukan karena indah. Aku memilihnya karena **sifat-sifat bunganya kebetulan adalah sifat yang dibutuhkan mesin ini** — dan begitu sifat itu dijadikan aturan, ia berhenti jadi puisi dan mulai berguna.

<br clear="right">

### Delapan sifat, delapan prinsip

| # | Sifat bunga jeumpa | Prinsip | Aturan yang diuji |
|---|---|---|---|
| 1 | **Harum mendahului tampak** — wangi tercium sebelum bunga terlihat | **Keputusan sebelum penjelasan** | Jalur tanpa LLM < 500 ms di CPU 8GB |
| 2 | **Kelopak membuka berlapis**, dari luar ke dalam | **Berlapis, berhenti saat cukup** | Jumlah langkah rata-rata dilaporkan |
| 3 | **Bunga kecil di pohon besar** — pohon 50 m, bunga segenggam | **Model kecil, sistem besar** | Model inti ≤ 40M, dijaga tes |
| 4 | **Batang lurus, kayu kuat, hijau abadi** | **Deterministik dan tahan lama** | 100 keputusan diputar ulang → identik |
| 5 | **Kuncup, mekar, dan yang gugur — semuanya berguna** | **Setiap tahap berguna** | Tiap checkpoint punya `USABLE.md` |
| 6 | **Tumbuh liar, tidak perlu ditanam** | **Tanpa infrastruktur** | Jalan penuh tanpa jaringan |
| 7 | **Semberbak, tidak menyengat** | **Jujur dan terkalibrasi** | Tidak ada angka tanpa bukti di `runs/` |
| 8 | **Ditarikan bersama, diukir di rumah** | **Terbuka, berlapis peran** | Apache-2.0; tiap keputusan besar = 1 ADR |

### Kenapa ini bukan hiasan

Jeumpa dulu tumbuh liar tanpa ditanam. Sekarang ia makin sulit ditemukan — sampai banyak anak muda Aceh bertanya: *"yang mana bunga Jeumpa itu?"*

Bunga yang tidak dirawat akan hilang. Pengetahuan juga begitu.

Itulah alasan `AGENTS.md` ada, kenapa setiap percobaan punya laporan, kenapa setiap keputusan punya catatan. Bukan birokrasi. Ini cara agar pekerjaan ini masih bisa dibaca — oleh orang lain, dan oleh kita sendiri enam bulan nanti.

---

## Cara kerjanya

### Satu keputusan, delapan langkah

<p align="center">
  <img src="assets/alur-keputusan.svg" alt="Alur satu keputusan: router, codec, predictor, decider, kalibrasi, conformal, risk gate, keluaran" width="100%">
</p>

Perhatikan dua hal.

Pertama: **langkah satu sampai enam tidak pernah memanggil LLM.** LLM baru masuk kalau kamu memintanya menjelaskan. Itu prinsip pertama — keputusan dulu, cerita kemudian. Alasannya sederhana: kalau kamu tanya "tiket ini ke departemen mana?", kamu butuh jawaban, bukan paragraf.

Kedua: ada panah dari langkah enam yang kembali ke langkah tiga. Di situlah penghematan terjadi. Kalau set jawaban sudah tinggal satu, tidak ada gunanya menghitung lapisan berikutnya.

### Kelopak yang membuka berlapis

<p align="center">
  <img src="assets/kelopak-berlapis.svg" alt="Animasi: kode hierarkis dari kasar ke halus" width="100%">
</p>

Model bahasa biasa menulis satu token per langkah. Seratus dua puluh delapan token berarti seratus dua puluh delapan langkah, dan setiap langkah harus membaca ulang semuanya.

Jeumpa memakai gagasan *next-concept*: teks lebih dulu dikodekan menjadi **hierarki kode**, dari satu kode yang mewakili garis besar, sampai ribuan kode yang mewakili detail. Generator lalu menggambar hierarki itu **satu lapisan per forward pass** — dua belas langkah, bukan seratus dua puluh delapan.

Dan setiap lapisan tidak mengulang dari nol. Ia memperbaiki sisa kesalahan lapisan sebelumnya:

```
ẑ⁽ᵏ⁾ = ẑ⁽ᵏ⁻¹⁾ + Rₖ(eₖ(rₖ))        "sejauh ini segini, perbaiki sisanya"
```

Kalau kamu pernah melihat pelukis bekerja — sketsa pensil, lalu arang, lalu cat dasar, lalu detail — itu persis gagasannya. Tahap kedua tidak menghapus tahap pertama; ia menambahkan apa yang belum ada.

### Susunan bagian

<p align="center">
  <img src="assets/susunan.svg" alt="Lapisan Jeumpa: serve, orkestrasi, decide/ncm/market, core" width="100%">
</p>

Bagian bawah tidak tahu apa-apa soal bahasa atau pasar. Ia hanya tahu angka. Itu disengaja: dengan begitu isi bagian atas bisa diganti tanpa membongkar fondasi.

Tiga *trait* yang mengikat semuanya:

```rust
trait Codec     { fn encode(&self, input: &Input) -> Codes; }
trait Predictor { fn step(&mut self, ctx: &Codes, level: usize) -> Dist; }
trait Decider   { fn decide(&self, features: &[f32], q: &Question) -> Decision; }
```

Karena ketiganya trait, runtime tidak peduli apakah kode datang dari teks, dari candle, atau dari gambar. Itulah arti teknis "satu mesin, banyak sumber".

---

## Apa yang sudah ada, apa yang belum

| Fase | Isi | Keadaan |
|---|---|---|
| 0 · Fondasi | tensor, operasi, MLP, XOR | ⬜ belum |
| 1 · Transformer | attention, RoPE, model bahasa kecil | ⬜ belum |
| 2 · Kuantisasi | Q4, kernel ternary | ⬜ belum |
| 3 · Decision engine | choice/score/noul, kalibrasi, conformal | ⬜ belum |
| 4 · NCM | tokenizer VQ bertingkat, generator | ⬜ belum |
| 5 · Hierarkis | head di atas kode, berhenti lebih awal | ⬜ belum |
| 6 · Pasar | Kronos, backtester, risk gate | ⬜ belum |
| 7 · Serve | API kompatibel OpenAI, WASM | ⬜ belum |
| 8 · Agen | loop perkakas, sandbox, audit | ⬜ belum |

Yang **sudah** ada: rencana lengkap, dokumentasi, kerangka repo, kriteria lulus per fase, dan tiga keputusan besar yang tercatat sebagai ADR.

---

## Mulai

Belum ada yang bisa dijalankan. Kalau kamu penasaran, ini yang akan ada setelah Fase 0:

```bash
cargo test                    # tes numerik untuk tensor dan operasi
cargo run -p jeumpa-serve     # menyapa, bukan melayani apa pun
./scripts/verify.sh           # fmt + clippy + test
```

Untuk sekarang, yang berguna dibaca: [`docs/design.md`](docs/design.md) untuk alasan tiap keputusan, dan [`docs/criteria.md`](docs/criteria.md) untuk melihat kapan sesuatu dianggap selesai.

---

## Struktur repo

```
jeumpa/
├── crates/
│   ├── jeumpa-core/      tensor · operasi · Q4 · ternary · determinisme
│   ├── jeumpa-decide/    head keputusan · kalibrasi · conformal · router
│   ├── jeumpa-ncm/       tokenizer + generator (inference)
│   ├── jeumpa-market/    Kronos · backtester · risk gate
│   └── jeumpa-serve/     API kompatibel OpenAI · CLI · WASM
├── train/                Python HANYA di sini (lihat ADR-0002)
├── docs/                 arsitektur · design · blueprint · criteria · ADR
├── configs/              konfigurasi model dan dataset
├── schemas/              skema JSON keluaran keputusan
├── runs/                 catatan tiap percobaan (masuk git, kecil)
├── assets/               banner dan diagram
├── scripts/              bench.sh · verify.sh
└── AGENTS.md             piagam dan aturan kerja
```

---

## Peta jalan

18 minggu, sembilan gate. Hanya tiga minggu yang butuh GPU — sisanya CPU, jadi kuota habis tidak menghentikan proyek.

| Minggu | Fase | Butuh GPU |
|---|---|---|
| 1 | Fondasi Rust | — |
| 2–3 | Transformer dari nol | — |
| 4 | Kuantisasi | — |
| 5–6 | Decision engine | — |
| 7 | Tokenizer NCM | ✅ 5 jam |
| 8–9 | Generator NCM | ✅ 17 jam |
| 10–11 | Head hierarkis | ✅ 2 jam |
| 12–13 | Kronos + backtester | — |
| 14–15 | Serve + WASM | — |
| 16–18 | Agen + keamanan | — |

Rinciannya di [`docs/blueprint.md`](docs/blueprint.md); syarat lulus tiap gate di [`docs/criteria.md`](docs/criteria.md).

---

## Dokumentasi

| Berkas | Isi |
|---|---|
| [architecture.md](docs/architecture.md) | trait, lapisan, invarian yang tidak boleh dilanggar |
| [design.md](docs/design.md) | sepuluh keputusan beserta alasannya |
| [blueprint.md](docs/blueprint.md) | urutan pembangunan 34 langkah |
| [criteria.md](docs/criteria.md) | kapan tiap gate dianggap lulus |
| [api.md](docs/api.md) | endpoint dan bentuk JSON |
| [data.md](docs/data.md) | aturan dataset dan anti-kebocoran |
| [testing.md](docs/testing.md) | matriks tes dan toleransi |
| [security.md](docs/security.md) | aset, ancaman, penjaganya |
| [ops-kaggle.md](docs/ops-kaggle.md) | checklist sesi GPU |
| [glossary.md](docs/glossary.md) | istilah AI dalam bahasa sederhana |
| [model-card.md](docs/model-card.md) | templat kartu model |
| [adr/](docs/adr/) | catatan keputusan |

---

## Berkontribusi

Proyek ini belum punya kode yang bisa dijalankan — dan justru sekarang waktu paling ringan untuk ikut. Tidak ada warisan rumit yang harus dipahami lebih dulu.

| Cara membantu | Contoh | Butuh apa |
|---|---|---|
| **Lapor** | bug, atau paragraf dokumen yang membingungkan | lima menit |
| **Kirim angka** | `./scripts/bench.sh` di HP, laptop tua, atau Raspberry Pi-mu | satu terminal |
| **Perbaiki dokumen** | satu penjelasan yang akhirnya bisa dipahami | satu pull request |
| **Tulis kode** | crate, tes, kernel, perkakas | baca `AGENTS.md` dulu |

Yang paling dibutuhkan sekarang: **angka dari mesin lemah**. Janji proyek ini adalah jalan di CPU 8GB, dan janji itu hanya bisa dibuktikan oleh orang yang memang punya mesin seperti itu.

Baca **[CONTRIBUTING.md](CONTRIBUTING.md)** untuk alurnya, **[AGENTS.md](AGENTS.md)** untuk piagam yang mengikat semua keputusan, dan **[CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md)** untuk aturan pergaulannya. Nama yang sudah membantu tercatat di **[CONTRIBUTORS.md](CONTRIBUTORS.md)**.

Ringkas aturannya: Rust untuk inti, Python hanya di `train/`, tanpa angka tanpa bukti, tanpa jaringan di jalur inti, tanpa menyentuh uang nyata.

> Kalau kamu hanya punya satu hal untuk diberikan, berikan **laporan bahwa sesuatu tidak bekerja**. Itu kontribusi yang paling sering diabaikan dan paling berguna.

---

## Catatan kejujuran

Bagian ini sengaja ada, dan sengaja tidak dihapus saat proyeknya mulai terlihat bagus.

**Yang belum ada.** Nol baris implementasi. Lima crate berisi komentar dokumen saja.

**Yang belum diukur.** Semua angka arsitektur di dokumen ini berasal dari paper *Next-Concept Modeling* dan batasan platform Kaggle. Tidak satu pun diukur di mesin sendiri. Angka "di bawah 500 ms" adalah target, bukan hasil.

**Yang belum dijalankan.** CI belum pernah dieksekusi; ia akan jalan pada push pertama dan hasilnya belum diketahui.

**Risiko terbesar.** Apakah NCM bisa dilatih pada skala ini tanpa GPU besar. Perkiraan kami bisa — papernya sendiri memakai 40 juta parameter untuk Sudoku — tapi itu perkiraan, dan akan diuji di minggu ketujuh.

Kalau nanti kenyataan berbeda dari dokumen ini, yang salah bukan kenyataannya. Kami perbarui dokumennya, catat alasannya di ADR, lalu lanjut.

---

## Lisensi

Apache-2.0. Lihat [LICENSE](LICENSE).

Nama dan filosofi mengambil inspirasi dari *bungong jeumpa*, bunga identitas Aceh. Proyek ini tidak berafiliasi dengan lembaga apa pun.
