# Changelog

Mengikuti Keep a Changelog. Versi naik setelah gate lulus, bukan setelah
setiap perubahan dokumentasi.

## [Unreleased]

### Changed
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

### Preserved
- ADR-0001: nama Jeumpa dan prinsip.
- ADR-0002: Rust core, Python training-only, ONNX.
- ADR-0003: GPU T4×2 sebagai opsi training Kaggle.
- ADR-0004: modul Bahasa Aceh offline; gateway tidak diserap.
- Implementasi attention dan modul Bahasa Aceh yang sudah ada.

## [0.0.1] — 2026-11-28
### Added
- Kerangka awal repository dan dokumentasi proyek.
