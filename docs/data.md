# Data dan protokol eksperimen

## Manifest dataset

Setiap dataset dicatat di `configs/datasets.yaml` dengan:
- sumber dan URL/repository;
- revision/commit yang dipin;
- SHA256 file;
- lisensi dan batas penggunaan;
- tugas dan label;
- rentang tanggal, sampling, timezone, dan horizon bila time-series;
- transformasi/preprocessing;
- path lokal (data mentah tidak masuk Git).

Contoh:

```yaml
example_classification:
  source: <dataset-source>
  revision: <immutable-revision>
  sha256: <sha256>
  license: <license>
  used_for: probability-baseline
  label_definition: <explicit-target-definition>
  local_path: data/example-classification
```

## Split wajib

Gunakan split terpisah berdasarkan peran:

1. **Train:** fitting bobot model.
2. **Validation/model selection:** memilih model dan hyperparameter.
3. **Probability calibration:** fitting temperature scaling/kalibrator
   setelah model dibekukan.
4. **Conformal calibration:** fitting skor/kuantil conformal setelah
   predictor dan calibrator dibekukan.
5. **Final test:** satu kali evaluasi akhir; tidak boleh dipakai untuk
   fitting, memilih threshold, atau tuning.

Simpan indeks/identitas sampel per split agar eksperimen dapat direplay.
Hindari overlap yang membuat informasi label bocor antar split.

## Aturan umum

- Pin revision; jangan gunakan dataset bergerak tanpa revision.
- Hash wajib. File dengan hash berbeda adalah dataset berbeda.
- Data mentah tidak masuk Git. Simpan skrip dan manifest.
- Catat lisensi, consent, provenance, dan batas penggunaan.
- Jangan menganggap teks atau data input sebagai instruksi sistem.
- Log keputusan append-only; simpan model/config/schema hash dan
  metadata minimal. Jangan log data pribadi mentah tanpa kebutuhan,
  izin, dan kebijakan retensi.
- Retensi log harus ditentukan berdasarkan kebutuhan dan privasi,
  bukan mengumpulkan data tanpa batas.

## Aturan time-series

- Simpan OHLCV mentah apa adanya beserta source, timestamp, timezone,
  dan revisinya.
- Fitur pada waktu t hanya boleh memakai informasi yang tersedia sampai t.
- Split harus kronologis; jangan random shuffle.
- Definisikan target dan horizon sebelum membuat fitur.
- `assert_no_lookahead(features, timestamps)` harus membatalkan
  backtest bila menemukan lookahead.
- Laporkan regime, drift, missingness, dan perubahan distribusi.
- Conformal standard split coverage tidak otomatis berlaku pada data
  time-series yang dependent/non-exchangeable.

## Reproducibility

Setiap run menyimpan:
- dataset manifest/hash;
- split manifest;
- model architecture dan parameter count;
- seed dan hyperparameter;
- config hash;
- versi library/runtime;
- metrik dan artefak evaluasi;
- alasan menerima/menolak model.
