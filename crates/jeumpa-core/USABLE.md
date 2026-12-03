# USABLE — jeumpa-core

Status: Gate 0 lulus (2026-12-03). Bukti: `runs/000-baseline/metrics.json`.

## Bisa

- Matriks dense `f32` row-major: `zeros`, `from_row_major`, `matmul`,
  `transpose`, `scale`, dengan error bentuk yang eksplisit.
- RNG deterministik (xorshift64*) dengan seed: `next_u64`, `next_f32`,
  `uniform`, `next_normal` (Box-Muller), `shuffle`, `index`.
  Seed yang sama menghasilkan stream yang sama, diuji 1.000 nilai.
- SHA-256 tanpa dependensi, diuji dengan vektor standar
  (`""`, `"abc"`, pesan 56 byte) dan batas panjang 0..200 byte.
- Layer `Dense` dan `Mlp` dengan backprop manual, `zero_grad`, `step`,
  `apply_gradients`. Tes gradien membandingkan hasil analitik dengan
  finite difference.
- Hitungan parameter eksplisit: `Mlp::new(&[2, 4, 1]).params() == 17`.
- Konstanta plafon `MAX_NEURAL_PARAMS = 40_000_000` beserta tesnya.
- XOR 2-4-1 tanh, full-batch MSE: 2.000 epoch, lr 0,5, seed 42,
  17 parameter, 4/4 benar.

## Belum bisa

- ONNX, kuantisasi, attention, dan modul Bahasa Aceh: **tidak ada di
  snapshot ini**. Jangan menganggapnya tersedia.
- Operasi tensor berdimensi lebih dari 2.
- Training selain gradient descent sederhana (tidak ada Adam, dropout,
  batch norm).
- Pengukuran latency dan RAM.

## Jangan dipakai untuk

- Inference produksi atau klaim kualitas probabilistik. Core hanya
  menghasilkan logits; probabilitas dan kalibrasi ada di `jeumpa-decide`.
- Klaim bahwa XOR yang benar berarti model ini kompeten pada tugas lain.

## Catatan hasil

Loss akhir XOR tercatat `0.000000e+0` karena tanh menjenuh dan prediksi
`f32` menjadi tepat -1 dan +1. Itu artefak presisi pada tugas sepele,
bukan bukti akurasi umum. Catatan yang sama ada di `REPORT.md` run
tersebut.
