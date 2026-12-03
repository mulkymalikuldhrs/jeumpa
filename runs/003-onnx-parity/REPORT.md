# Run 003 — kontrak artefak, ekspor ONNX, parity Python↔Rust

Tanggal: 2026-12-03 · Fase 3 (sebagian) · Status: **kontrak, ekspor, dan
parity terukur; gate belum lulus**.

## Lingkup

Model terpilih dari Run 002 (softmax regression WDBC, 62 parameter)
dibekukan sebagai artefak dengan kontrak versi, diekspor ke ONNX, lalu
dijalankan di Rust. Pertanyaan yang dijawab di sini: *apakah graph ONNX
dan eksekutor Rust menghasilkan probabilitas yang sama dengan Python pada
input yang sama?*

Yang **tidak** dijawab di sini: latency, peak RAM, replay lintas proses,
isolasi jaringan, dan perilaku pada model lain.

## Yang dilakukan

1. **Kontrak artefak v1** — `docs/model-artifact.md` dan
   `schemas/model-bundle.schema.json` (ADR-0004). Bundle berisi
   `model.json` (bobot, mean/std dari split train, temperature, hash
   konfigurasi dan dataset, deklarasi graph) dan `model.onnx`.
2. **Ekspor** — `train/export_onnx.py` membangun graph
   `Softmax((features @ W + b) / T)`, opset 17, IR 8, memvalidasi dengan
   `onnx.checker`, lalu menulis referensi ONNX Runtime dan membandingkannya
   dengan NumPy langsung dari bobot bundle.
3. **Eksekutor Rust** — `crates/jeumpa-onnx`: pembaca protobuf/JSON tanpa
   dependensi dan eksekutor terbatas `MatMul`, `Add`, `Div`, `Softmax`,
   `Identity`. Operator lain ditolak dengan error bernama.
4. **Fixture bersama** — 57 baris test hasil split tercatat (seed 1337)
   distandardisasi dengan statistik train, ditulis ke `fixture.json`.
5. **Parity** — `onnx_parity check` menjalankan graph di Rust dan
   membandingkan setiap nilai dengan `python_reference.json`.

## Hasil terukur

| Item | Nilai |
|---|---:|
| Baris fixture (split test) | 57 |
| Nilai probabilitas dibandingkan | 114 |
| Selisih absolut maksimum | **1,192e-7** |
| Selisih absolut rata-rata | 3e-9 (dibulatkan 9 desimal) |
| Toleransi (ADR-0002) | 1e-5 |
| Argmax identik | 57 / 57 |
| Akurasi test dari ONNX | 0,982456 |
| Eksekusi ulang identik | ya |
| ONNX Runtime (Python) | 1.32.0 |
| NumPy vs ONNX (sisi Python) | 7,45e-9 |
| Opset / IR | 17 / 8 |
| Node | MatMul, Add, Div, Softmax |
| Ukuran `model.onnx` | 625 byte |
| Parameter dipelajari | 62 (batas 40.000.000) |
| Elemen inisialisasi dimuat | 63 (62 + temperature) |

`metrics.json` Gate 1/2 tidak berubah: runner menghasilkan berkas yang
byte-identik dengan commit Gate 2 (selisih `git diff` kosong).

## Artefak dan hash

| Berkas | SHA256 |
|---|---|
| `runs/002-wdbc-baseline/model.json` | `72b26fc9e1b7a0c6a5acc31ea804d5af35095db78b014a4ee8351c4ae630d308` |
| `runs/002-wdbc-baseline/model.onnx` | `2d73853503a5d006a43a562ef878b124055232a574b3d23e3866fd1983b2d10b` |
| `runs/003-onnx-parity/fixture.json` | `67a3d2b70c1fc49a4cc6785c3c0386c3fda48fb61afe3be407e8b1a7a6924ba0` |

Hash dicatat di `parity.json` dan `metrics.json`. Model 625 byte ikut git
sebagai pengecualian `.gitignore` yang beralasan, supaya parity dapat
direproduksi tanpa menjalankan ulang training.

## Cara mereproduksi

```bash
.venv/bin/python -m pip install -r train/requirements.txt
./scripts/parity.sh
```

Urutan: latih ulang model tercatat → tulis fixture → ekspor ONNX +
referensi Python → jalankan di Rust dan bandingkan. Skrip keluar dengan
kode bukan nol bila parity gagal.

## Batas

- Satu keluarga model (softmax regression), satu dataset publik, satu
  seed, 57 baris test. MLP belum diekspor.
- Sisi Rust adalah eksekutor terbatas, bukan runtime ONNX umum; graph di
  luar empat operator akan ditolak.
- Latency, peak RAM, replay lintas proses, dan uji isolasi jaringan belum
  diukur. Gate 3 karena itu belum boleh ditandai lulus.
- `parity.json` hanya menyatakan kesamaan numerik, bukan kualitas
  probabilitas; kalibrasi dan batasnya tetap milik Run 002.
