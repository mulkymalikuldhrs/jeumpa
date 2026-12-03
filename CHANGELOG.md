# Changelog

Mengikuti Keep a Changelog. Versi naik setelah gate lulus, bukan setelah
setiap perubahan dokumentasi.

## [Unreleased]

### Added
- `jeumpa-decide::decision`: kepala keputusan tanpa dependensi yang
  mengeluarkan JSON sesuai `schemas/decision.schema.json` — prediction,
  uncertainty (`calibrated`, `calibration_method`, `prediction_set`,
  `nominal_coverage`, `unbound`, `abstain`, `reason_codes`), decision, dan
  metadata (model, `config_hash`, schema version, `levels_used`, `ms`).
  Kebijakan abstain sama dengan Gate 2 (set kosong menang atas low
  confidence) dan `decision.choice` selalu `null` saat abstain; head
  menolak kelas duplikat/kosong, jumlah probabilitas yang tidak cocok,
  label set di luar rentang, serta ambang/coverage tidak valid. Tes
  integrasi memvalidasi keluaran terhadap berkas schema dengan kontrol
  negatif.
- Policy abstain Gate 2 menggabungkan ambang `max_prob` dengan prediction
  set conformal: set kosong selalu abstain, alasannya dihitung terpisah
  (`abstained_empty_set`, `abstained_low_confidence`), dan hasil policy
  `max_prob` saja tetap dilaporkan sebagai pembanding. WDBC: 6/57 abstain
  dengan selective risk 0 pada 51 yang dijawab; sintetis tidak berubah
  (0 set kosong).
- Reliability bins (15 bin dengan count, mean confidence, dan accuracy,
  sebelum dan sesudah kalibrasi) ditulis ulang ke kedua `metrics.json`;
  jumlah count diverifikasi sama dengan jumlah sampel test. Metrik
  conformal sintetis kini mencatat `empty_sets` dan `singleton_sets`.
- Kontrak artefak model v1 (`docs/model-artifact.md`) dengan schema
  `schemas/model-bundle.schema.json` dan ADR-0004: bundle `model.json`
  (bobot, preprocessing, kalibrasi, deklarasi graph) + `model.onnx`
  (opset 17, IR 8).
- `crates/jeumpa-onnx`: pembaca protobuf ONNX dan JSON minimal tanpa
  dependensi, serta eksekutor terbatas untuk `MatMul`, `Add`, `Div`,
  `Softmax`, dan `Identity`; operator lain ditolak dengan error bernama.
- `train/export_onnx.py` dan `train/requirements.txt`: ekspor bundle ke
  ONNX, validasi `onnx.checker`, dan referensi ONNX Runtime + NumPy.
- `scripts/parity.sh` dan `runs/003-onnx-parity/`: parity Python↔Rust
  pada 57 baris test WDBC, 114 nilai probabilitas, selisih maksimum
  1,19e-7 (toleransi 1e-5), argmax identik 57/57.
- `wdbc_baseline.rs` menulis `runs/002-wdbc-baseline/model.json` dan
  mengembalikan statistik standardisasi train; `metrics.json` Gate 1/2
  tetap byte-identik dengan commit sebelumnya.
- `jeumpa-decide::ood`: ambang pada target false-positive rate,
  `DetectionReport` (TP/FN/FP/TN beserta rate), skor `1 - max_prob` dan
  RMS fitur terstandardisasi, dengan tes.
- Reliability bins disimpan ke `metrics.json` untuk kedua run, sebelum
  dan sesudah kalibrasi.
- Pengukuran OOD/unbound pada WDBC: dua detektor, dua set unbound
  tercatat (`shift_plus_3sd`, `permuted_columns`), false-positive pada
  test, dan false-negative pada set unbound.
- Dataset nyata pertama: WDBC (UCI ID 17, CC BY 4.0) di `data/wdbc/`
  dengan `PROVENANCE.md` (URL, tanggal, hash arsip dan CSV, lisensi,
atribusi, definisi label) dan entri `configs/datasets.yaml`.
- `crates/jeumpa-decide/examples/wdbc_baseline.rs`: pipeline Fase 1 pada
  data nyata dengan split lima arah tercatat, standardisasi dari train
  saja, dan uji sensitivitas conformal.
- Bukti `runs/002-wdbc-baseline/metrics.json` dan `REPORT.md`, termasuk
  perbandingan langsung dengan baseline sintetis.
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
- Fase 1 kini punya bukti pada dataset nyata, bukan hanya sintetis;
  logistic regression kembali mengalahkan MLP, dan 6 prediction set
  kosong pada WDBC dicatat sebagai celah Gate 2.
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
