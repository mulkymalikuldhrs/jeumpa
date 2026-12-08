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

## Dataset yang terdaftar

| Dataset | Lisensi | Dipakai di | Berkas |
|---|---|---|---|
| `synthetic-gaussian-blobs-v1` (dihasilkan) | CC0-1.0 | `runs/001-probability-baseline` | tidak ada berkas; generator deterministik |
| WDBC, UCI ID 17 | CC BY 4.0 | `runs/002-wdbc-baseline` | `data/wdbc/wdbc.csv`, `data/wdbc/PROVENANCE.md` |
| WDBC Prognostic, UCI ID 16 | CC BY 4.0 | `runs/002-wdbc-baseline` (OOD eksternal) | `data/wdbc-prognostic/wdbc-prognostic.csv`, `data/wdbc-prognostic/PROVENANCE.md` |
| Bitstamp BTC/USD 1 menit, Kaggle versi 802 | CC BY-SA 4.0 | `runs/015-phase5-split` (Fase 5) | tidak di-commit; 381 MB, dipin di `configs/datasets.yaml` |

WDBC adalah pengecualian yang disengaja terhadap aturan "data mentah
tidak masuk Git": berkasnya kecil (569 baris, ~120 KB), lisensinya
mengizinkan redistribusi dengan atribusi, dan menyimpannya di repo
membuat run dapat direplay tanpa unduhan. Atribusi dan hash tercatat di
`data/wdbc/PROVENANCE.md` dan `configs/datasets.yaml`.

Dataset prognostic (ID 16) disimpan dengan alasan yang sama: 198 baris,
~40 KB, CC BY 4.0, dan dibutuhkan agar pengukuran OOD dapat direplay tanpa
unduhan. Berkasnya memuat **semua** baris yang diterbitkan, tetapi 156 di
antaranya mengulang vektor fitur WDBC — kedua dataset berasal dari basis
gambar yang sama. Run membuang baris duplikat itu saat evaluasi dan
mencatat jumlahnya; hanya 42 kasus yang benar-benar di luar WDBC yang
dipakai sebagai set OOD. Rinciannya di
`data/wdbc-prognostic/PROVENANCE.md`.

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
- Data mentah tidak masuk Git. Simpan skrip dan manifest. Pengecualian
  hanya untuk dataset kecil berlisensi jelas yang dibutuhkan agar run
  dapat direplay tanpa unduhan; sertakan hash, lisensi, atribusi, dan
  provenance di dalam repo.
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
