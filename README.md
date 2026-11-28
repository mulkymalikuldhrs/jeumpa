# Jeumpa

**predictive · concept · decision** — *semerbak, bukan menyengat*

Mesin AI kecil yang memutuskan, bukan mengobrol. Jalan di CPU, offline,
tanpa server dan tanpa akun. Model inti tidak lebih dari 40 juta parameter.

Bungong jeumpa adalah bunga identitas Aceh. Kelopaknya membuka berlapis
dari luar ke dalam — dan begitulah Jeumpa bekerja: dari konsep kasar ke
detail halus, berhenti begitu sudah cukup. Alasannya ada di
[docs/design.md](docs/design.md).

> **Status: rencana.** Belum ada implementasi. Crate masih kerangka kosong.

## Status

| Fase | Keadaan |
|---|---|
| 0 · Fondasi      | ⬜ belum |
| 1 · Transformer  | ⬜ belum |
| 2 · Kuantisasi   | ⬜ belum |
| 3 · Decision     | ⬜ belum |
| 4 · NCM          | ⬜ belum |
| 5 · Hierarkis    | ⬜ belum |
| 6 · Kronos       | ⬜ belum |
| 7 · Serve/WASM   | ⬜ belum |

## Prinsip

1. Keputusan sebelum penjelasan.
2. Berlapis, dan berhenti saat cukup.
3. Model kecil, sistem besar. Batas 40M.
4. Bisa diputar ulang persis, atau tidak dihitung.
5. Setiap tahap berguna — tulis untuk apa.
6. Tanpa server, tanpa akun, tanpa jaringan.
7. Tanpa angka, tanpa klaim.
8. Terbuka, tercatat, bisa diukir ulang.

## Struktur

    crates/     inti Rust: core, decide, ncm, market, serve
    train/      Python, hanya untuk training dan evaluasi
    docs/       arsitektur, design, blueprint, criteria, ADR
    configs/    konfigurasi model dan dataset
    runs/       catatan tiap percobaan (masuk git, kecil)
    web/        WASM dan halaman statis (belum ada)

## Mulai

    cargo test
    cargo run -p jeumpa-serve

## Dokumentasi

- [architecture.md](docs/architecture.md) — bagaimana ia disusun
- [design.md](docs/design.md) — kenapa diputuskan begitu
- [blueprint.md](docs/blueprint.md) — apa dibangun lebih dulu
- [criteria.md](docs/criteria.md) — kapan dianggap selesai
- [glossary.md](docs/glossary.md) — istilah, dengan bahasa sederhana
- [adr/](docs/adr/) — catatan keputusan

## Lisensi

Apache-2.0. Lihat [LICENSE](LICENSE).
