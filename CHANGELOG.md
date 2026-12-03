# Changelog

Mengikuti Keep a Changelog. Versi naik setelah gate lulus, bukan setelah
setiap perubahan dokumentasi.

## [Unreleased]

### Added
- `jeumpa-core`: matriks dense, RNG deterministik, SHA-256 tanpa
  dependensi, layer dense, dan MLP dengan backprop manual serta tes
  gradien.
- `jeumpa-decide`: distribusi probabilitas tervalidasi, Brier, NLL,
  accuracy, confusion matrix, manifest split lima arah, softmax
  regression, temperature scaling, ECE dengan bin, split conformal, dan
  evaluasi abstain/selective risk.
- Bukti Gate 0 dan Gate 1: `runs/000-baseline/metrics.json`,
  `runs/001-probability-baseline/metrics.json`, `REPORT.md` keduanya,
  `USABLE.md` untuk kedua crate, dan `configs/prob_baseline.yaml`.

### Changed
- Status dokumentasi diselaraskan dengan isi repository: klaim angka XOR
  lama diganti hasil terukur, dan klaim bahwa attention serta crate
  `jeumpa-aceh` sudah ada dihapus karena tidak ada di snapshot ini.
- Temperature scaling dilaporkan sebagai hasil campuran: NLL dan Brier
  turun, ECE naik tipis pada 120 sampel test.
- Arah utama Jeumpa ditetapkan probability-first melalui ADR-0005.
- Plafon 40M diperjelas sebagai jumlah gabungan parameter neural yang
  aktif bersama pada satu konfigurasi inference.
- Roadmap diubah agar probabilistic baseline, calibration, conformal,
  dan abstain mendahului NCM/Transformer/Kronos.
- Dokumentasi API dan JSON Schema diarahkan ke output probabilistik
  terstruktur; belum mengklaim endpoint terimplementasi.
- Data protocol memisahkan train, validation, probability calibration,
  conformal calibration, dan final test.
- README dan ringkasan bahasa diselaraskan dengan status repository
  yang sebenarnya.
- `scripts/sync-remotes.sh` tidak lagi memakai ulang `origin` untuk
  GitLab, tidak pernah memakai `--force`, dan menolak push bila mirror
  memiliki commit yang tidak ada di HEAD; tersedia mode `--check` dan
  `--dry-run`. `docs/mirrors.md` mencatat keadaan ref yang benar-benar
  terbaca pada 2026-12-03.

### Preserved
- ADR-0001: nama Jeumpa dan prinsip.
- ADR-0002: Rust core, Python training-only, ONNX.
- ADR-0003: GPU T4×2 sebagai opsi training Kaggle.
- Keputusan modul Bahasa Aceh offline dan gateway yang tidak diserap;
  berkas ADR-0004 sendiri tidak ada di snapshot ini, begitu pula
  implementasi attention dan crate `jeumpa-aceh`.

## [0.0.1] — 2026-11-28
### Added
- Kerangka awal repository dan dokumentasi proyek.
