# ADR-0004 — Modul bahasa Aceh diserap dari JeumpaLM, gateway tidak

**Status:** diterima · 2026-11-29
**Konteks:** dua proyek berbeda memakai nama Jeumpa.

## Keadaan sebelum keputusan ini

Ada dua hal yang sama-sama bernama Jeumpa:

| Proyek | Isi | Jaringan |
|---|---|---|
| **Jeumpa** (repo ini) | mesin keputusan Rust, ≤ 40M parameter, offline | nol |
| **JeumpaLM** | gateway 30+ provider LLM gratis, Python + JS, server `:3456`, modul bahasa Aceh dengan terjemahan Google dan scraping `kata.web.id` | wajib |

JeumpaLM lebih tua dan lebih besar (1,3–1,6 MB), tetapi ia bukan mesin
keputusan: ia router prompt. Dua-duanya tidak bisa hidup dalam satu repo
tanpa saling merusak batas keras.

## Keputusan

1. **Jeumpa (repo ini) yang bertahan.** Ia yang punya piagam, gate, dan
   batas keras. JeumpaLM diarsipkan, bukan dihapus, supaya riwayatnya
   tetap bisa dibaca.
2. **Yang diserap: modul bahasa Aceh, bagian offlinenya saja.**
   `crates/jeumpa-aceh` memuat leksikon 120 kata (disalin apa adanya dari
   `src/python/aceh.py`), `detect`, `analyse`, `tokenize`, dan aturan
   akhiran `-nyan` / `-nyoe`. Ambang deteksi tetap 0,15 seperti aslinya.
3. **Yang tidak diserap, dan alasannya:**
   - Gateway 30+ provider — melanggar Piagam #6 (tanpa jaringan).
   - Terjemahan via `translate.googleapis.com` — jaringan, dan hasilnya
     tidak bisa diputar ulang (Piagam #4).
   - Scraping `kata.web.id` — jaringan, dan bergantung pada HTML pihak
     ketiga yang bisa berubah tanpa pemberitahuan.
   - Rute HTTP `/v1/aceh/*` — Piagam #6: tanpa server.
4. **Crate ini tanpa dependensi.** Bukan kebetulan: kalau nanti ada yang
   menambah `reqwest` ke sini, tes `lexicon_is_deduplicated` tetap hijau
   tetapi piagamnya sudah dilanggar. Jaga lewat review, bukan lewat tes.

## Akibat

- Deteksi bahasa Aceh bisa dipakai di jalur cepat tanpa jaringan, dengan
  biaya satu pencarian linear atas 120 kata.
- Terjemahan Aceh–Indonesia **tidak** tersedia di repo ini. Kalau nanti
  dibutuhkan, jalannya adalah model kecil yang dilatih di `train/` dan
  diekspor ke ONNX (ADR-0002), bukan panggilan API.
- Glosarium yang dulu diisi dari jaringan sekarang kosong secara desain.
  `analyse()` mengembalikan kata yang cocok; artinya ada di `docs/glossary.md`
  bila ditulis manusia.

## Yang perlu diingat

Leksikon disalin, bukan diimpor. Kalau daftar kata di JeumpaLM bertambah,
salinan ini tidak ikut berubah. Itu disengaja: repo arsip tidak boleh
menjadi sumber kebenaran yang bergerak.
