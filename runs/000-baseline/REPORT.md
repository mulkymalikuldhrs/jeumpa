# Run 000 — XOR baseline

- Tanggal: 2026-12-03
- Git SHA: worktree (belum di-commit saat run)
- Hash konfigurasi: `sha256:277cd7e5b38a85f1e33fc72216aaffdf435f4df1ddd1b89010e1a7f464fcf4fb`
- Revisi dataset: XOR, 4 sampel tetap (bukan dataset eksternal)
- SHA256 dataset: tidak relevan (4 baris literal di contoh)
- Label definition: target `-1` untuk input sama, `+1` untuk input berbeda
- Split manifest: tidak ada split; 4 dari 4 pola dievaluasi
- Perangkat: CPU x86-64, Linux, `rustc 1.100.1`
- Versi runtime/library: tanpa dependensi eksternal
- Seed: 42
- Durasi: di bawah 1 detik

## Model

- Architecture: 2 → 4 (tanh) → 1 (linear)
- Total parameter gabungan: 17
- Checkpoint/model hash: tidak ada checkpoint; bobot dibuat dari seed 42
- Export format: tidak ada (belum ONNX)
- Calibration method: tidak ada

## Metrik

| Metrik | Nilai | Split | Catatan |
|---|---:|---|---|
| Accuracy | 4/4 | semua pola | ambang tanda prediksi |
| MSE akhir | 0,000000e+0 | semua pola | tanh jenuh; lihat catatan |
| Max absolute error | 0,000000e+0 | semua pola | prediksi tepat -1/+1 pada f32 |
| Paritas NumPy (matmul) | 5,67e-8 | fixture 3x4 · 4x5 | toleransi 1e-5, `numpy_parity.json` |
| Paritas NumPy (transpose) | 0,0 | fixture 3x4 | toleransi 1e-5 |

## USABLE — checkpoint ini bisa dipakai untuk apa

- Bisa: membuktikan fondasi numerik, backprop, dan determinisme RNG
  bekerja pada tugas sepele.
- Belum bisa: apa pun tentang probabilitas, kalibrasi, atau performa umum.
- Jangan dipakai untuk: klaim kualitas model atau inference produksi.

## Yang mengejutkan

Loss tepat nol bukan karena optimisasi ajaib. Dengan hanya empat titik,
tanh menjenuh dan prediksi `f32` menjadi persis -1 dan +1, sehingga error
underflow ke nol. Versi pertama contoh ini memakai update per-sampel dan
**divergen ke NaN**; itu diperbaiki menjadi full-batch dan dicatat di sini
karena hasil negatif tetap bukti.

## Langkah berikutnya

Jangan menambah kapasitas. Langkah berikutnya adalah baseline
probabilitas di `runs/001-probability-baseline/`.
