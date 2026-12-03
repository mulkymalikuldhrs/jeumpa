# Model Card — template model probabilistik Jeumpa

Jangan mengisi bagian dengan perkiraan. Gunakan `N/A — belum diukur`
sampai ada artefak bukti.

## Identitas
- Nama dan versi:
- Model/config hash:
- Jumlah parameter total (encoder + predictor + learned heads):
- Ukuran artefak dan format:
- Lisensi:
- Tanggal training dan runtime:

## Intended use
- Domain dan populasi:
- Tugas/target:
- Label definition:
- Prediction horizon/unit:
- Output type: binary / multiclass / regression distribution / time-series distribution:

## Data
- Dataset, revision, SHA256, lisensi:
- Train/validation/probability-calibration/conformal-calibration/test split:
- Jumlah sampel tiap split:
- Periode dan timezone:
- Known sampling/selection bias:

## Training
- Architecture:
- Parameter count:
- Seed dan hyperparameter:
- Hardware dan durasi:
- Preprocessing:
- Checkpoint/hash:

## Evaluasi
- Baseline:
- Accuracy/confusion matrix:
- Brier Score:
- NLL:
- ECE (binning, bins, sample count):
- Reliability diagram:
- Coverage nominal dan empirical:
- Average prediction-set size:
- Abstention rate dan selective risk:
- OOD false-positive/false-negative:
- Latency dan peak RAM pada perangkat acuan:

## Calibration
- Method:
- Calibration split:
- Before/after metrics:
- Calibration limitations:

## Bisa dan tidak bisa
- Kemampuan yang terbukti:
- Domain/bahasa yang diuji:
- Kondisi gagal:
- Out-of-distribution cases:

## Jangan dipakai untuk
- Live-money execution atau transaksi otomatis.
- Keputusan medis/hukum tanpa profesional.
- Keputusan high-stakes di luar domain evaluasi.
- Data pribadi tanpa izin dan dasar pemrosesan.
