# USABLE — attention (runs/001-attention)

Status: bagian pertama Phase 1. Gate Phase 1 **belum** lulus.

## Bisa dipakai untuk

- Self-attention satu head dengan mask kausal: `scaled_dot_product_attention`.
- Multi-head dengan proyeksi Q/K/V/O yang bisa dilatih: `MultiHead::new` + `forward`.
- Rotary position embedding: `rope` (norma vektor terjaga, posisi 0 = identitas).
- Bahan pembangun blok transformer: keluarannya `f32` row-major, deterministik
  (`repeat_max_abs_diff = 0` pada `metrics.json`).

## Belum bisa dipakai untuk

- Inferensi produksi: belum ada KV cache, belum ada batching, belum ada
  kuantisasi, dan belum diukur latensi maupun RAM.
- Klaim kualitas model: belum ada training, belum ada karakter LM, belum ada
  `replay.rs`. Tidak ada angka akurasi di sini dan tidak boleh dikarang.
- Urutan panjang: biaya O(seq²) apa adanya; belum ada varian efisien.

## Jangan dipakai untuk

- Menyimpulkan bahwa Jeumpa sudah "punya transformer". Yang ada baru
  primitifnya, belum model yang dilatih.
- Membandingkan kecepatan dengan implementasi lain. Tidak ada benchmark di
  `runs/001-attention`.

## Angka yang tercatat

Dari `runs/001-attention/metrics.json` (seq 4, d_model 8, 2 head, seed 42,
288 parameter):

- `repeat_max_abs_diff = 0.000e0` — dua pemanggilan identik, bit sama.
- `causal_isolation_max_abs_diff = 0.000e0` — mengubah nilai masa depan tidak
  mengubah baris masa lalu.
- `rope_norm_drift = 4.768e-7` — drift norma rotasi, di bawah 1e-5.

Tidak diukur: latensi, RAM, ECE, loss training.
