# train/

Python hanya di sini (ADR-0002). Inti tetap Rust.

Alur: latih di Rust/pipeline tercatat, tulis bundle `model.json`, ekspor
ke ONNX, lalu jalankan di Rust.

## Isi

- `export_onnx.py` — membaca `runs/002-wdbc-baseline/model.json`,
  membangun graph `Softmax((features @ W + b) / T)`, memvalidasi dengan
  `onnx.checker`, menulis `model.onnx`, menjalankan ONNX Runtime pada
  fixture bersama, dan menulis `python_reference.json`. Berhenti dengan
  kode bukan nol bila bundle melanggar kontrak
  (`docs/model-artifact.md`).
- `codebook.py` — pipeline codebook residual k-means tahap B: latih pada
  train split WDBC (3 level × 16 entri, inisialisasi deterministik,
  aritmetika `f32` yang sama dengan `jeumpa_ncm::train_codebooks`), tulis
  artefak `codebook.json`, `codebook.vq` (format kanonik
  `jeumpa-residual-codebook` v1, bit `f32` + checksum FNV-1a 64; lihat
  `docs/codebook-format.md`), dan `train_codes.txt`, lalu ukur MSE dan
  variance explained pada tiap split termasuk final test dan terhadap
  kontrol codebook acak. Hanya stdlib. Dijalankan lewat
  `./scripts/codebook.sh`; hasilnya di
  `runs/012-codebook-reconstruction/`.
- `repeated_kfold.py` — agregasi 25 `metrics.json` dari
  `crates/jeumpa-decide/examples/repeated_kfold.rs`, menghitung SD
  lipatan, SD antar-pengulangan, dan interval Nadeau–Bengio terkoreksi,
  lalu membandingkannya dengan interval bootstrap 10 seed di
  `runs/004-seed-sweep/summary.json`. Hanya stdlib. Hasil:
  `runs/014-repeated-kfold/`.
- `bayes_ceiling.py` — batas akurasi tugas sintetis Fase 1: Monte Carlo
  pengklasifikasi Bayes (pusat terdekat) pada 200.000 sampel, seed tetap,
  lalu sapuan skala pemisahan pusat. Hanya stdlib. Jalankan dari akar repo:
  `python3 train/bayes_ceiling.py`; hasilnya di
  `runs/018-bayes-ceiling/`. Gunanya menjawab apakah akurasi masih bisa
  naik: tidak, model sudah di batas 0,7165.
- `kronos_compare.py` — pembanding Kronos untuk Fase 5. Membaca
  `plan.csv` dari `jeumpa-market/examples/phase5_scores.rs`, menjalankan
  Kronos (PyTorch, CPU) pada konteks 512 bar, dan menulis
  `predictions.csv` + `model.json`; metriknya dihitung Rust dengan baris
  dan label yang sama. Butuh `torch`, `pandas`, `numpy`, `einops`,
  `safetensors`, dan repo Kronos di `--kronos-repo`. Hasil:
  `runs/020-kronos-comparison/`. Versi pustaka dicatat di `model.json`
  setiap run, bukan di `requirements.txt`, karena harness ini memakai
  versi yang tersedia di mesin uji.
- `requirements.txt` — versi `numpy`, `onnx`, dan `onnxruntime` yang
  dipakai saat bukti parity dibuat.

## Menjalankan

```bash
python3 -m venv .venv
.venv/bin/python -m pip install -r train/requirements.txt
./scripts/parity.sh
```

`scripts/parity.sh` menjalankan seluruh urutan: latih ulang model
tercatat, tulis fixture dari split test yang sama, ekspor ONNX, lalu
bandingkan keluaran Python dan Rust. Hasilnya di
`runs/003-onnx-parity/`.

```bash
./scripts/codebook.sh
```

Skrip itu juga menjalankan `crates/jeumpa-ncm/examples/codebook_parity.rs`
untuk membuktikan codebook hasil Python bit-identik dengan trainer Rust, dan
`crates/jeumpa-ncm/examples/codebook_reload.rs` untuk membuktikan
`codebook.vq` dimuat kembali menjadi tokenizer yang menulis berkas dan kode
train yang sama (`serialization.json`, diperiksa `--parity`).

Python tidak boleh dipakai untuk logika produk di luar `train/`.
