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

Python tidak boleh dipakai untuk logika produk di luar `train/`.
