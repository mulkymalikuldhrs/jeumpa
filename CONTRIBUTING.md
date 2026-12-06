# Berkontribusi

Jeumpa sedang membangun mesin prediksi probabilistik dan keputusan
terstruktur. Fondasi numerik sudah memiliki hasil yang dapat dijalankan;
probability engine masih dalam tahap pembangunan. Kontribusi dokumentasi,
pengujian, data, dan hasil negatif yang terukur sama berharganya dengan
kode.

## Sebelum mulai

Baca:
- [`AGENTS.md`](AGENTS.md) — piagam, batas 40M, aturan data dan gate.
- [`docs/adr/0005-probability-first.md`](docs/adr/0005-probability-first.md)
  — arah probability-first.
- [`docs/architecture.md`](docs/architecture.md) — batas komponen.
- [`docs/criteria.md`](docs/criteria.md) — syarat gate.
- [`docs/security.md`](docs/security.md) — keamanan data dan model.

Jangan menganggap roadmap sebagai implementasi yang sudah selesai.
Periksa kode dan bukti di `runs/`.

## Area kontribusi

1. **Probability baseline:** distribusi binary/multiclass, baseline
   sederhana, Brier Score, NLL, dan evaluasi.
2. **Calibration dan uncertainty:** ECE, reliability, conformal,
   abstention, OOD.
3. **Rust inference:** ONNX, parity, replay, latency, dan RAM.
4. **Data:** provenance, label definition, split manifest, dan
   anti-leakage.
5. **Dokumentasi:** jelaskan kemampuan, batas, dan hasil yang benar-benar
   sudah diverifikasi.
6. **Eksperimen model kompleks:** NCM, attention, Transformer, dan
   time-series harus dibandingkan dengan baseline held-out.

## Alur kerja

```bash
git checkout -b feat/probability-baseline
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test --all
./scripts/verify.sh
```

Satu branch/PR sebaiknya punya satu tujuan. Jangan menggabungkan perubahan
kode, format massal, dan perubahan desain yang tidak berkaitan.

## Standar teknis

- Rust untuk core, inference, dan serving. MSRV dikunci `1.88`
  (`rust-version` di `Cargo.toml`); `./scripts/verify.sh` mengompilasi
  seluruh target dengan toolchain itu bila terpasang.
- Python hanya di `train/` untuk training/evaluasi.
- ONNX sebagai kontrak model.
- Total parameter neural yang dimuat bersama tidak boleh melebihi 40M.
- 40M adalah plafon, bukan target.
- Jalur keputusan v1 tidak bergantung pada LLM atau network.
- Tidak ada bobot yang diperbarui diam-diam di produksi.
- Setiap dependensi baru wajib memiliki alasan, lisensi kompatibel, dan
  catatan ADR; persyaratan ini berlaku untuk semua dependensi baru.

## Standar data dan metrik

Setiap eksperimen mencatat dataset revision/hash, lisensi, label
definition, split, seed, config hash, environment, dan metrik.

Pisahkan train, validation/model-selection, probability-calibration,
conformal-calibration, dan final test. Untuk time-series gunakan split
kronologis dan anti-lookahead.

Jangan gunakan accuracy sebagai pengganti metrik probabilitas. Laporkan
Brier, NLL, ECE (termasuk binning dan jumlah sampel), reliability,
coverage, average set size, abstention rate, dan selective risk sesuai
jenis tugas.

## Gate

Gate lulus hanya jika:
1. Tes hijau.
2. Metrik tersimpan di `runs/<session>/metrics.json`.
3. `USABLE.md` menjelaskan bisa/belum bisa/jangan dipakai untuk apa.
4. Hasil dijelaskan kepada pemilik.
5. Commit menyertakan angka atau referensi bukti.

Hasil negatif yang terukur tetap kontribusi. Klaim tanpa bukti tidak.

## Keamanan dan batas

- Jangan commit credential, model besar, atau data mentah.
- Jangan menambahkan network I/O ke `jeumpa-core`.
- Jangan menggunakan dependensi dengan lisensi yang tidak kompatibel.
- Tidak ada live-money execution atau transaksi otomatis.
- Prediction bukan order; risk gate tetap terpisah.
- Agen bekerja dalam sandbox dan menghasilkan diff untuk review.

## Menulis ADR

Gunakan `docs/adr/0000-template.md`. Nomor berikutnya harus mengikuti
ADR tertinggi yang sudah ada. Jangan mengubah ADR historis untuk
menyembunyikan keputusan lama; buat ADR baru yang menyatakan keputusan
yang menggantikan atau memperjelasnya.

## Commit

Gunakan format `type(scope): summary`, misalnya:
- `feat(decide): add multiclass Brier score`
- `test(calibration): cover temperature scaling`
- `docs(architecture): clarify probability pipeline`

## Melaporkan bug

Sertakan commit, OS/perangkat, perintah, input minimal, hasil aktual,
hasil yang diharapkan, dan toleransi numerik bila relevan.
