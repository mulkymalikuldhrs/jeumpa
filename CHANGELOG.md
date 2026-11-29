# Changelog

Mengikuti Keep a Changelog, versi mengikuti SemVer. Angka `x` naik setiap
gate lulus.

## [Unreleased]

### Added
- `jeumpa-core::attention`: scaled dot-product dengan mask kausal,
  multi-head Q/K/V/O, dan RoPE — 12 tes hijau, angka di
  `runs/001-attention/metrics.json`
- `crates/jeumpa-aceh`: leksikon, `detect`, `analyse`, `tokenize`,
  aturan akhiran `-nyan`/`-nyoe` — diserap dari JeumpaLM, tanpa jaringan
- Kerangka repo: lima crate, folder `train/`, `docs/`, `runs/`
- Dokumentasi: arsitektur, design, blueprint, criteria, api, data,
  testing, ops-kaggle, keamanan, glosarium, model card
- Tiga ADR awal beserta templatnya
- README lengkap: banner, ilustrasi, tiga diagram
- `CONTRIBUTING.md`, `CONTRIBUTORS.md`, `CODE_OF_CONDUCT.md`
- Templat pull request dan issue
### Changed
- `AGENTS.md` diperluas: batas keras, gate, etika
- `jeumpa-aceh`: 13 kata Indonesia biasa (`dan`, `dalam`, `kamu`, `susah`,
  `le`, `si`, `tak`, `sana`, `kadang`, `sabab`, `sangkut`, `galak`, `awak`)
  dibuang dari leksikon; kalimat Indonesia ber-`dan` kini berskor 0,0

### Decisions
- ADR-0004: modul bahasa Aceh diserap dari JeumpaLM, gateway tidak
- ADR-0001: nama proyek `jeumpa` beserta delapan prinsipnya
- ADR-0002: Rust untuk inti, Python hanya untuk training
- ADR-0003: GPU T4×2 di Kaggle, bukan TPU

---

## [0.0.1] — 2026-11-28
### Added
- Dokumen rencana. Belum ada kode.
