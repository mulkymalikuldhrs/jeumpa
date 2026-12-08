# USABLE — jeumpa-decide

Status: Gate 1 lulus pada tugas sintetis dan pada data nyata WDBC, dan
Gate 2 lulus dengan batas yang dinyatakan (2026-12-03). Bukti:
`runs/001-probability-baseline/metrics.json` dan
`runs/002-wdbc-baseline/metrics.json`.
Yang belum: detektor OOD yang cukup kuat pada pergeseran nyata. Sejak 2026-12-04 model terpilih dan MLP
diekspor ke ONNX dan parity Python↔Rust diukur untuk keduanya (lihat
`crates/jeumpa-onnx/USABLE.md`, `runs/003-onnx-parity/parity.json`, dan
`runs/005-wdbc-mlp/parity.json`); angka Gate 1/2 di bawah tidak berubah.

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

## Angka yang benar-benar terukur — tugas sintetis, seed 1337 (satu split)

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

## Angka yang benar-benar terukur — WDBC (data nyata), seed 1337 (satu split)

Dataset UCI ID 17, CC BY 4.0, 569 sampel, 30 fitur; split 285/85/85/57/57.

| Metrik | Prior | Logistic | MLP |
|---|---:|---:|---:|
| Accuracy (test) | 0,596 | 0,982 | 0,965 |
| Brier (test) | 0,4834 | 0,0243 | 0,0611 |
| NLL (test) | 0,6765 | 0,0484 | 0,0930 |
| Parameter | 2 | 62 | 530 |

Model terpilih pada seed ini: logistic regression (pada sweep 10 seed
validasi memilih logistic 6/10 dan MLP 4/10). Temperature `T = 0,399` (di bawah 1:
probabilitas dipertajam) menurunkan NLL 0,0484 → 0,0291, Brier 0,0243 →
0,0198, dan ECE 0,0393 → 0,0184. Conformal nominal 0,90 → coverage
0,8947 dengan rata-rata set 0,895: 51 set tunggal dan **6 set kosong**
pada 57 sampel test. Uji sensitivitas pada probabilitas mentah memberi
angka identik, jadi set kosong bukan akibat temperature scaling. Abstain
ambang 0,60 dengan set kosong sebagai abstain: 6 dari 57 (0,1053)
abstain, semuanya karena set kosong; selective risk 0,0000 pada 51 yang
dijawab. Policy `max_prob` saja menjawab 57/57 dengan selective risk
0,0175, dan angka itu tetap dilaporkan sebagai pembanding.

## Rentang antar-seed — 10 seed (sintetis dan WDBC)

Angka di atas adalah satu split. Setiap seed mengulang seluruh pipeline
data/split, fitting, pemilihan model, temperature, conformal, lalu satu
kali evaluasi test; bukti di `runs/004-seed-sweep/summary.json`.

| Metrik (test) | Sintetis rata-rata (min–maks) | WDBC rata-rata (min–maks) |
|---|---:|---:|
| Accuracy | 0,7175 (0,6250–0,8167) | 0,9667 (0,9123–1,0000) |
| NLL | 0,6709 (0,5497–0,7896) | 0,1459 (0,0075–0,3481) |
| ECE sebelum → sesudah | 0,0986 → 0,1026 | 0,0365 → 0,0386 |
| Coverage conformal (nominal 0,90) | 0,8967 (0,8333–0,9333) | 0,9158 (0,7895–0,9825) |
| Model terpilih pada validation | logistic 10/10 | logistic 6/10, MLP 4/10 |

Sebaran antar-seed (varians populasi 10 seed, ditulis ke
`runs/004-seed-sweep/summary.json`): akurasi SD 0,0537 sintetis dan 0,0254
WDBC; NLL SD 0,0758 dan 0,0965; ECE sesudah kalibrasi SD 0,0165 dan
0,0156; coverage SD 0,0321 dan 0,0495. Perubahan ECE akibat kalibrasi
(+0,0041 dan +0,0022) lebih kecil dari SD-nya, jadi arahnya tidak bisa
disimpulkan; dengan 10 seed, selisih rata-rata di bawah ~2 stderr
(akurasi 0,034 dan 0,016) tidak bisa dibedakan dari noise.

Interval kepercayaan 95 % untuk rata-rata 10 seed dihitung dengan
percentile bootstrap (10.000 resampel, seed sebagai unit resampling) dan
disimpan di blok `confidence_intervals` pada `summary.json`: sintetis
accuracy 0,7175 (0,6850–0,7508), NLL 0,6709 (0,6240–0,7173), ECE sesudah
kalibrasi 0,1026 (0,0927–0,1130), coverage 0,8967 (0,8758–0,9158); WDBC
accuracy 0,9667 (0,9509–0,9807), NLL 0,1459 (0,0881–0,2061), ECE 0,0386
(0,0285–0,0478), coverage 0,9158 (0,8825–0,9421). Interval Wilson per seed
untuk accuracy dan coverage ikut tersimpan, tetapi yang dikutip tetap
bootstrap karena sampel antar-seed tumpang tindih. Interval ini hanya
berlaku untuk 10 split yang dijalankan.

Accuracy per arsitektur pada 10 seed yang sama: sintetis logistic 0,7175
vs MLP 0,6833; WDBC sama persis di 0,9649 untuk keduanya, sedangkan NLL
rata-rata logistic 0,1189 vs MLP 0,1846. Karena kedua model dievaluasi pada
split yang sama dalam satu seed, blok `paired_logistic_vs_mlp` di
`summary.json` menghitung selisih berpasangan (bootstrap 10 seed, 10.000
resampel): NLL −0,1007 (CI 95 % −0,1459 sampai −0,0589) sintetis dan
−0,0657 (−0,1041 sampai −0,0282) WDBC; accuracy +0,0342 (0,0150–0,0517)
sintetis dan 0,0000 (−0,0070 sampai 0,0070) WDBC. Temperature menurunkan
NLL di 8/10 seed sintetis dan 7/10 seed WDBC, tetapi rata-rata ECE naik di
kedua tugas. Jadi klaim yang boleh dipertahankan: logistic unggul pada NLL
di kedua tugas dan pada akurasi hanya di sintetis (di WDBC seri), dan
temperature bukan perbaikan ECE yang terjamin.

## Angka OOD yang terukur (WDBC, split test 57 sampel)

Ambang ditetapkan pada validation dengan target false-positive 0,05
(5 dari 85 sampel ter-flag untuk kedua detektor).

Set OOD adalah **WDBC Prognostic** (UCI ID 16, CC BY 4.0) di
`data/wdbc-prognostic/`: 30 fitur inti sel yang sama, pasien dan endpoint
berbeda. Sebanyak 156 dari 198 barisnya mengulang vektor fitur WDBC persis
(kedua dataset dari basis gambar yang sama), jadi baris itu dibuang saat
evaluasi dan tersisa 42 kasus.

| Set | Detektor `1 - max_prob` | Detektor RMS fitur |
|---|---:|---:|
| test (in-distribution, 57) | 6 ter-flag = FPR 0,105 | 4 ter-flag = FPR 0,070 |
| WDBC Prognostic, 42 kasus | deteksi 2/42, FN 40 → FNR 0,952 | deteksi 6/42, FN 36 → FNR 0,857 |

Sepuluh seed memberi gambaran yang sama: detection rate 0–0,048
(rata-rata 0,029) untuk `1 - max_prob` dan 0,048–0,262 (rata-rata 0,143)
untuk RMS fitur, sementara FPR pada test 0–0,140 (rata-rata 0,046 dan
0,065). Artinya pada covariate shift nyata dengan skema fitur yang sama,
kedua detektor menangkap kurang dari seperempat kasus eksternal.
Pembanding lamanya — set sintetis `+3 SD` dan kolom diacak — mudah
dideteksi karena kerusakannya ekstrem; itu sebabnya set itu diganti.

## Belum bisa

- Detektor OOD yang andal: FNR pada kohort eksternal nyata masih 0,952
  (`1 - max_prob`) dan 0,857 (RMS fitur), dan set eksternalnya hanya 42
  kasus dengan modalitas yang sama.
- Reliability diagram sebagai gambar (bin dan count sudah tersimpan).
- Endpoint `/v1/decide`: kepala keputusan sudah ada sebagai pustaka dan
  keluarannya lolos schema, tetapi belum ada server, CLI, atau validasi
  request HTTP.
- Serving/CLI, replay lintas runtime dengan hash model/config/input,
  dan pengukuran latency/RAM. Nilai `ms` diisi pemanggil, belum diukur
  oleh kepala keputusan.
- Klaim conformal pada data non-exchangeable (time-series).
- Varians dari prosedur split berulang (repeated k-fold) sudah diukur
  untuk 5 lipatan × 5 pengulangan pada dataset tetap
  (`runs/014-repeated-kfold/`); bootstrap 10 seed lebih sempit 2,1–2,5×
  untuk ECE dan coverage. Generalisasi ke K/R lain belum diukur.
- Perbandingan antar-dataset yang adil: WDBC jauh lebih mudah dan
test-nya hanya 57 sampel.

## Jangan dipakai untuk

- Klaim performa pada domain nyata: WDBC adalah benchmark diagnostik
  publik 569 sampel, bukan target deployment.
- Menyatakan "model 70% yakin" sebagai probabilitas kejadian tanpa
  kalibrasi pada data yang relevan.
- Menyatakan conformal menjamin setiap prediksi individual.
- Keputusan high-stakes, uang nyata, atau tindakan otomatis.
