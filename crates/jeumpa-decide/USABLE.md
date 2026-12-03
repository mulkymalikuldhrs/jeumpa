# USABLE — jeumpa-decide

Status: Gate 1 lulus pada tugas sintetis (2026-12-03).
Bukti: `runs/001-probability-baseline/metrics.json`.
Gate 2 **belum** lulus: OOD/unbound belum ada.

## Bisa

- `Distribution`: validasi finite, non-negatif, dan jumlah 1 dalam
  toleransi `1e-5`; softmax stabil numerik; softmax dengan temperature;
  `argmax`, `max_prob`, `prob`.
- Metrik dengan definisi tertulis:
  - Brier multiclass: rata-rata `sum_k (p_k - y_k)^2`.
  - NLL: rata-rata `-ln(clip(p_true, eps, 1))`, eps wajib dicatat.
  - Accuracy dan confusion matrix (`matrix[actual][predicted]`).
- `SplitManifest`: lima peran (train, validation, probability
  calibration, conformal calibration, test), alokasi deterministik,
  validasi partisi, dan penolakan role kosong.
- `SoftmaxRegression` (multinomial logistic regression) tanpa dependensi,
  full-batch gradient descent dengan L2.
- Temperature scaling: fitting pada split kalibrasi dengan grid + golden
  section pada NLL; mengembalikan satu skalar.
- ECE equal-width dengan bin, count, mean confidence, dan accuracy per
  bin — bukan hanya satu angka.
- Split conformal: skor `1 - p_true`, kuantil hingga coverage 1,0,
  prediction set, serta laporan empirical coverage dan rata-rata ukuran
  set.
- Evaluasi abstain: abstention rate, selective risk, answered accuracy.

## Angka yang benar-benar terukur (tugas sintetis, satu seed)

| Metrik | Prior | Logistic | MLP |
|---|---:|---:|---:|
| Accuracy (test) | 0,275 | 0,675 | 0,625 |
| Brier (test) | 0,6697 | 0,4362 | 0,5039 |
| NLL (test) | 1,1032 | 0,7272 | 0,8577 |
| Parameter | 3 | 15 | 131 |

Model terpilih: logistic regression (NLL validasi 0,6100 vs 0,7272).
Temperature `T = 1,183`: NLL test 0,7272 → 0,7173, Brier 0,4362 → 0,4315,
tetapi ECE 0,0979 → 0,1009 (naik). Conformal nominal 0,90 → coverage
0,9083, rata-rata set 1,80 pada 120 sampel test. Abstain ambang 0,60 →
abstention 0,3417, selective risk 0,2278 pada 79 sampel yang dijawab.

## Belum bisa

- OOD/unbound detector dan false-positive/false-negative-nya.
- Decision head dan output sesuai `schemas/decision.schema.json`.
- Serving/CLI, replay lintas runtime, dan pengukuran latency/RAM.
- Klaim conformal pada data non-exchangeable (time-series).
- Varians antar-seed: run ini hanya satu seed.

## Jangan dipakai untuk

- Klaim performa pada domain nyata. Dataset-nya sintetis.
- Menyatakan "model 70% yakin" sebagai probabilitas kejadian tanpa
  kalibrasi pada data yang relevan.
- Menyatakan conformal menjamin setiap prediksi individual.
- Keputusan high-stakes, uang nyata, atau tindakan otomatis.
