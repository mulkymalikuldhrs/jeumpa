# USABLE — jeumpa-decide

Status: Gate 1 lulus pada tugas sintetis dan pada data nyata WDBC, dan
Gate 2 lulus dengan batas yang dinyatakan (2026-12-03). Bukti:
`runs/001-probability-baseline/metrics.json` dan
`runs/002-wdbc-baseline/metrics.json`.
Yang belum: OOD pada data OOD nyata. Sejak 2026-12-03 model terpilih juga diekspor ke
ONNX dan parity Python↔Rust diukur (lihat `crates/jeumpa-onnx/USABLE.md`
dan `runs/003-onnx-parity/parity.json`); angka Gate 1/2 di bawah tidak
berubah.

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
- Evaluasi abstain: abstention rate, selective risk, answered accuracy,
  dan policy gabungan `max_prob` + prediction set conformal yang
  memperlakukan set kosong sebagai abstain (dengan hitungan terpisah
  untuk set kosong dan low confidence).
- Reliability bins tersimpan: index, batas, count, mean confidence, dan
  accuracy per bin untuk kondisi sebelum dan sesudah kalibrasi.
- `ood`: ambang pada target false-positive rate, skor `1 - max_prob` dan
  RMS fitur terstandardisasi, serta `DetectionReport` berisi TP/FN/FP/TN
  dengan false-positive, false-negative, dan detection rate.
- `decision`: kepala keputusan yang mengeluarkan JSON sesuai
  `schemas/decision.schema.json` (prediction, uncertainty dengan
  `abstain`/`unbound`/`reason_codes`, decision, dan metadata berisi model,
  config hash, schema version, `levels_used`, serta `ms`). Kebijakannya
  sama dengan Gate 2: set conformal kosong atau `max_prob` di bawah ambang
  berarti abstain, set kosong menang, dan `decision.choice` selalu `null`
  saat abstain. Keluaran deterministik (urutan kunci tetap), dan tes
  integrasi memvalidasinya terhadap schema dari berkas, termasuk kontrol
  negatif yang harus ditolak.

## Angka yang benar-benar terukur — tugas sintetis, satu seed

| Metrik | Prior | Logistic | MLP |
|---|---:|---:|---:|
| Accuracy (test) | 0,275 | 0,675 | 0,625 |
| Brier (test) | 0,6697 | 0,4362 | 0,5039 |
| NLL (test) | 1,1032 | 0,7272 | 0,8577 |
| Parameter | 3 | 15 | 131 |

Model terpilih: logistic regression (NLL validasi 0,6100 vs 0,7272).
Temperature `T = 1,183`: NLL test 0,7272 → 0,7173, Brier 0,4362 → 0,4315,
tetapi ECE 0,0979 → 0,1009 (naik). Conformal nominal 0,90 → coverage
0,9083, rata-rata set 1,80 pada 120 sampel test; 0 set kosong. Abstain
ambang 0,60 → abstention 0,3417 (41 low-confidence), selective risk
0,2278 pada 79 sampel yang dijawab.

## Angka yang benar-benar terukur — WDBC (data nyata), satu seed

Dataset UCI ID 17, CC BY 4.0, 569 sampel, 30 fitur; split 285/85/85/57/57.

| Metrik | Prior | Logistic | MLP |
|---|---:|---:|---:|
| Accuracy (test) | 0,596 | 0,982 | 0,965 |
| Brier (test) | 0,4834 | 0,0243 | 0,0611 |
| NLL (test) | 0,6765 | 0,0484 | 0,0930 |
| Parameter | 2 | 62 | 530 |

Model terpilih: logistic regression. Temperature `T = 0,399` (di bawah 1:
probabilitas dipertajam) menurunkan NLL 0,0484 → 0,0291, Brier 0,0243 →
0,0198, dan ECE 0,0393 → 0,0184. Conformal nominal 0,90 → coverage
0,8947 dengan rata-rata set 0,895: 51 set tunggal dan **6 set kosong**
pada 57 sampel test. Uji sensitivitas pada probabilitas mentah memberi
angka identik, jadi set kosong bukan akibat temperature scaling. Abstain
ambang 0,60 dengan set kosong sebagai abstain: 6 dari 57 (0,1053)
abstain, semuanya karena set kosong; selective risk 0,0000 pada 51 yang
dijawab. Policy `max_prob` saja menjawab 57/57 dengan selective risk
0,0175, dan angka itu tetap dilaporkan sebagai pembanding.

## Angka OOD yang terukur (WDBC, split test 57 sampel)

Ambang ditetapkan pada validation dengan target false-positive 0,05
(5 dari 85 sampel ter-flag untuk kedua detektor).

| Set | Detektor `1 - max_prob` | Detektor RMS fitur |
|---|---:|---:|
| test (in-distribution) | 6/57 ter-flag = FPR 0,105 | 4/57 ter-flag = FPR 0,070 |
| `shift_plus_3sd` (57 sampel) | deteksi 0/57, FN 57 | deteksi 57/57, FN 0 |
| `permuted_columns` (57 sampel) | deteksi 16/57, FN 41 | deteksi 0/57, FN 57 |

Dua set unbound itu adalah korupsi sintetis dari baris test yang
didokumentasikan, bukan data dari domain lain. Hasil ini menunjukkan
kedua detektor saling melengkapi, dan bahwa confidence tinggi bukan bukti
input masih dalam distribusi.

## Belum bisa

- OOD pada data OOD nyata; yang ada baru set unbound sintetis.
- Reliability diagram sebagai gambar (bin dan count sudah tersimpan).
- Endpoint `/v1/decide`: kepala keputusan sudah ada sebagai pustaka dan
  keluarannya lolos schema, tetapi belum ada server, CLI, atau validasi
  request HTTP.
- Serving/CLI, replay lintas runtime dengan hash model/config/input,
  dan pengukuran latency/RAM. Nilai `ms` diisi pemanggil, belum diukur
  oleh kepala keputusan.
- Klaim conformal pada data non-exchangeable (time-series).
- Varians antar-seed: setiap run hanya satu seed.
- Perbandingan antar-dataset yang adil: WDBC jauh lebih mudah dan
test-nya hanya 57 sampel.

## Jangan dipakai untuk

- Klaim performa pada domain nyata: WDBC adalah benchmark diagnostik
  publik 569 sampel, bukan target deployment.
- Menyatakan "model 70% yakin" sebagai probabilitas kejadian tanpa
  kalibrasi pada data yang relevan.
- Menyatakan conformal menjamin setiap prediksi individual.
- Keputusan high-stakes, uang nyata, atau tindakan otomatis.
