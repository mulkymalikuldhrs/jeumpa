# Laporan Fase 5 — baseline per horizon pada split kronologis (Bitstamp 1 menit)

- Tanggal: 2026-12-12
- Tahap: ADR-0007 §6, baseline sebelum Kronos
- Perangkat: CPU x86-64, Linux, build `--release`, sekitar 1 menit untuk 6,5 juta bar
- Perintah: `./scripts/phase5-baseline.sh` (default `OUT=runs/019-phase5-baseline`)
- Bukti: `runs/019-phase5-baseline/metrics.json`
- Kode: `crates/jeumpa-market/examples/phase5_baseline.rs`; metrik dan ECE dari
  `jeumpa-decide` (`brier_multiclass`, `nll`, `expected_calibration_error`,
  `accuracy`)

## Kenapa run ini ada

`runs/015-phase5-split/` sudah membuktikan split kronologis dan aturan
anti-lookahead, tetapi belum ada model sama sekali. ADR-0007 §6 meminta
baseline pada horizon yang sama sebelum Kronos dipakai. Run ini mengisi
celah itu dan mencatat Brier, NLL, dan ECE di setiap peran split.

## Metode

1. **Data dan split tidak berubah.** CSV, pembersihan, batas tahun, embargo
   1.440 bar, dan aturan celah 5 menit sama persis dengan
   `runs/015-phase5-split/`: 7.852.603 baris dibaca, 1.312.419 dibuang
   (volume 0 dan OHLC identik), 6.540.184 dipertahankan, SHA256
   `1ad97b18…fef4a`.
2. **Fitur** empat angka dari `jeumpa-market`: log return 1, 5, dan 15
   menit serta volatilitas return 15 menit. Fitur hanya membaca bar ≤ `t`.
3. **Normalisasi** z-score dengan mean dan simpangan baku dari sampel train
   saja. Statistiknya ditulis ke `metrics.json` per horizon.
4. **Kelas** dari kuantil train saja: `down` bila `r < q33`, `flat` bila
   `q33 ≤ r ≤ q67`, `up` bila `r > q67`.
5. **Model.**
   - `prior`: frekuensi kelas train, satu distribusi tetap.
   - `logistic_regression`: softmax regression dari `jeumpa-decide`, 15
     parameter, learning rate 0,5, 500 epoch, L2 0,001, seed 20261212.
6. **Sampel fitting.** Setiap baris train ke-*stride* dipakai (292.808 /
   283.392 / 238.054 baris), karena 2,3 juta baris penuh tidak muat dalam
   batas waktu perintah. Evaluasi memakai **semua** baris berlabel di tiap
   peran: 2,53 juta baris test pada horizon 5 dan 60 menit.
7. **Metrik** dengan definisi `jeumpa-decide`: Brier = rata-rata
   `sum_k (p_k − y_k)^2`; NLL = rata-rata `−ln(clip(p_true, 1e-12, 1))`;
   ECE = 15 bin equal-width, `sum_b (n_b/n)·|akurasi_b − keyakinan_b|`.

Tidak ada temperature scaling, conformal, abstain, atau biaya dagang di run
ini. Threshold tidak disentuh setelah train.

## Hasil — horizon 5 menit

| Peran | Model | Brier | NLL | ECE | Akurasi | Sampel |
|---|---|---:|---:|---:|---:|---:|
| validation | prior | 0,6652 | 1,0964 | 0,0707 | 0,4107 | 506.831 |
| validation | logistic | 0,6400 | 1,0601 | 0,0517 | 0,4419 | 506.831 |
| prob. calibration | prior | 0,6655 | 1,0969 | 0,0547 | 0,3947 | 517.391 |
| prob. calibration | logistic | 0,6458 | 1,0682 | 0,0374 | 0,4243 | 517.391 |
| conformal calibration | prior | 0,6678 | 1,1003 | 0,0598 | 0,2802 | 520.453 |
| conformal calibration | logistic | 0,6708 | 1,1039 | 0,0715 | 0,3354 | 520.453 |
| **test** | prior | **0,6631** | **1,0933** | 0,1745 | 0,5145 | 2.530.478 |
| **test** | logistic | **0,6103** | **1,0191** | 0,1076 | 0,5251 | 2.530.478 |

## Hasil — horizon 60 menit (horizon gerbang)

| Peran | Model | Brier | NLL | ECE | Akurasi | Sampel |
|---|---|---:|---:|---:|---:|---:|
| validation | prior | 0,6636 | 1,0941 | 0,1487 | 0,4887 | 506.221 |
| validation | logistic | 0,6207 | 1,0334 | 0,0822 | 0,5054 | 506.221 |
| prob. calibration | prior | 0,6642 | 1,0949 | 0,1207 | 0,4607 | 516.889 |
| prob. calibration | logistic | 0,6290 | 1,0449 | 0,0639 | 0,4773 | 516.889 |
| conformal calibration | prior | 0,6674 | 1,0998 | 0,0417 | 0,2983 | 520.013 |
| conformal calibration | logistic | 0,6696 | 1,1018 | 0,0698 | 0,3402 | 520.013 |
| **test** | prior | **0,6628** | **1,0928** | 0,1922 | 0,5322 | 2.524.677 |
| **test** | logistic | **0,5997** | **1,0046** | 0,0982 | 0,5386 | 2.524.677 |

## Hasil — horizon 1440 menit

| Peran | Model | Brier | NLL | ECE | Akurasi | Sampel |
|---|---|---:|---:|---:|---:|---:|
| validation | prior | 0,6623 | 1,0920 | 0,2166 | 0,5566 | 492.292 |
| validation | logistic | 0,6231 | 1,0369 | 0,1526 | 0,5517 | 492.292 |
| prob. calibration | prior | 0,6621 | 1,0919 | 0,2231 | 0,5631 | 505.568 |
| prob. calibration | logistic | 0,6255 | 1,0406 | 0,1506 | 0,5508 | 505.568 |
| conformal calibration | prior | 0,6654 | 1,0967 | 0,0619 | 0,4019 | 509.043 |
| conformal calibration | logistic | 0,6565 | 1,0842 | 0,0168 | 0,4064 | 509.043 |
| **test** | prior | **0,6609** | **1,0901** | 0,2832 | 0,6232 | 2.428.438 |
| **test** | logistic | **0,5948** | **0,9957** | 0,1993 | 0,6196 | 2.428.438 |

## Yang bisa dan tidak bisa disimpulkan

- **Bisa:** pada ketiga horizon, logistic regression lebih rendah dari prior
  dalam Brier dan NLL di split test. Selisih NLL 0,074 / 0,088 / 0,094
  (6,8 % / 8,1 % / 8,7 % dari NLL prior). ECE logistic juga lebih rendah di
  test pada ketiga horizon.
- **Belum bisa:** angka ini belum diuji dengan selang kepercayaan atau
  beberapa seed, dan tidak ada pembanding MLP maupun Kronos. Karena itu ini
  baseline, bukan klaim keunggulan yang stabil.
- **Penting:** akurasi prior lebih tinggi dari logistic pada horizon 1440
  menit (0,6232 versus 0,6196). Prior selalu menjawab `flat`, dan kelas itu
  memang 53–62 % dari test. Jadi akurasi saja menyesatkan di tugas ini;
  Brier dan NLL adalah ukuran yang dilaporkan.
- **Kalibrasi belum selesai.** ECE test logistic masih 0,098–0,199. Itu
  urusan temperature scaling di split probability-calibration (2020), belum
  dikerjakan.
- **Belum ada biaya.** Tidak ada spread, fee, slippage, atau backtest. Gate
  5 tetap `[ ]`.
- **Pergeseran rezim terlihat.** Pada split conformal (2021) akurasi kedua
  model turun jauh ke sekitar 0,34–0,41, sedangkan ECE logistic justru
  rendah (0,017–0,072). Model menjawab lebih ragu di tahun itu, jadi
  keyakinannya lebih cocok, bukan lebih benar.

## Cara replay

```bash
./scripts/phase5-baseline.sh
```

Skrip menulis ulang `runs/019-phase5-baseline/metrics.json`. Nilainya
diharapkan sama karena tidak ada RNG (seed tetap), jam, atau jaringan di
jalur ini; waktu fitting di JSON bisa berbeda.
