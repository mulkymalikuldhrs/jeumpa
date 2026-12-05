# Run 005 — bundle MLP WDBC dan parity ONNX Python↔Rust

Tanggal: 2026-12-04 · Fase 3 (sebagian) · Status: **parity MLP terukur;
gate belum lulus**.

## Lingkup

Run 003 membuktikan eksekutor Rust hanya pada softmax regression. Run ini
memperluas kontrak artefak v1 ke keluarga `mlp` dan menguji jalur yang
sama pada model dengan satu layer hidden `tanh`:

```
probabilities = Softmax((tanh(z @ W0^T + b0) @ W1^T + b1) / T)
```

Pertanyaan yang dijawab: *apakah eksekutor Rust menghasilkan
probabilitas yang sama dengan ONNX Runtime untuk graph MLP pada fixture
yang sama dengan kasus linear?*

Yang **tidak** dijawab: apakah MLP lebih baik daripada regresi logistik,
latency, peak RAM, replay lintas proses, dan isolasi jaringan.

## Model

MLP dilatih di dalam `wdbc_baseline` yang sama: lebar `[30, 16, 2]`,
aktivasi `tanh`, 120 epoch, batch 32, learning rate 0,05, seed 1337,
split lima arah 285/85/85/57/57, standardisasi dari split train saja.

- Parameter: 530 (`30×16+16` + `16×2+2`).
- Seleksi validasi (NLL) memilih **regresi logistik** (0,0537 vs 0,1428),
  sehingga `model.selected_for_gate2` bernilai `false`. Bundle MLP ada
  untuk menguji kontrak, bukan untuk mengklaim keunggulan.
- Temperature MLP difit pada logits MLP di split
  probability-calibration, terpisah dari temperature model terpilih.

## Hasil terukur

| Item | Linear (Run 003) | MLP (Run 005) |
|---|---:|---:|
| Baris fixture | 57 | 57 |
| Nilai probabilitas dibandingkan | 114 | 114 |
| Selisih absolut maksimum | 1,192e-7 | **2,046e-12** |
| Selisih absolut rata-rata | 3,26e-9 | 1,80e-14 |
| Toleransi (ADR-0002) | 1e-5 | 1e-5 |
| Argmax identik | 57/57 | 57/57 |
| Akurasi test dari ONNX | 0,982456 | 0,964912 |
| Eksekusi ulang identik | ya | ya |
| NumPy vs ONNX (sisi Python) | 7,45e-9 | 1,02e-12 |
| Node | MatMul, Add, Div, Softmax | MatMul, Add, Tanh, MatMul, Add, Div, Softmax |
| Parameter dipelajari | 62 | 530 |
| Elemen inisialisasi dimuat | 63 | 531 |
| Ukuran `model.onnx` | 685 byte | 2775 byte |

Selisih MLP lebih kecil karena kedua sisi menjalankan urutan operasi yang
sama persis (satu layer hidden), sedangkan kasus linear melibatkan
matmul 30→2 dengan akumulasi yang sedikit berbeda antara BLAS dan
penjumlahan berurutan Rust. Keduanya jauh di bawah toleransi.

## Artefak dan hash

| Berkas | SHA256 |
|---|---|
| `runs/005-wdbc-mlp/model.json` | `d537dc4c5a6e5ba955ae4a7eed26af332405d90802745e4a794a7d7a6ee51519` |
| `runs/005-wdbc-mlp/model.onnx` | `ed76b2f2b13033a8a86fc2ce42f8b2f87b0d02ad6e3c133726e84dd292e03245` |
| `runs/005-wdbc-mlp/python_reference.json` | ditulis `train/export_onnx.py`, hash model dicatat di dalamnya |
| `runs/003-onnx-parity/fixture.json` | `67a3d2b70c1fc49a4cc6785c3c0386c3fda48fb61afe3be407e8b1a7a6924ba0` |

`model.json` dan `model.onnx` divalidasi terhadap
`schemas/model-bundle.schema.json`; hash dicatat di `parity.json` dan
`metrics.json` di direktori ini.

## Cara mereproduksi

```bash
.venv/bin/python -m pip install -r train/requirements.txt
./scripts/parity.sh
```

`parity.sh` menjalankan enam langkah: latih ulang dan tulis kedua bundle →
tulis fixture → ekspor linear → ekspor MLP → jalankan graph linear di
Rust → jalankan graph MLP di Rust. Skrip keluar bukan nol bila salah
satu parity gagal.

## Batas

- Satu dataset publik (WDBC), satu seed, 57 baris test; kedua model
  dievaluasi pada baris yang sama.
- MLP di sini hanya satu layer hidden dengan `tanh`/`relu`. Arsitektur
  lain, dropout, dan normalisasi batch belum masuk kontrak.
- Eksekutor Rust tetap terbatas; `Sigmoid` atau `BatchNormalization`
  ditolak dengan nama operatornya.
- Latency, peak RAM, replay lintas proses, dan isolasi jaringan belum
  diukur, jadi Gate 3 belum boleh ditandai lulus.
- Angka ini membuktikan kesamaan numerik, bukan kualitas probabilitas;
  kalibrasi dan batasnya tetap milik Run 002.
