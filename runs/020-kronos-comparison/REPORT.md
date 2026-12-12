# 020 — Kronos-mini versus baseline Fase 5

Tanggal: 12 Desember 2026

Pertanyaan: apakah Kronos, model fondasi K-line, lebih baik daripada
baseline sederhana Jeumpa pada target dan split yang sama?

Jawaban singkat: **tidak pada kualitas probabilitas.** Kronos sedikit lebih
akurat pada horizon 5 menit, tetapi Brier, NLL, dan ECE-nya lebih buruk, dan
pada horizon 60 menit semua metrik lebih buruk. Horizon 1.440 menit belum
dijalankan.

## Cara angka ini dibuat

1. `phase5_scores plan` memilih 300 bar test berjarak seragam untuk setiap
   horizon dari split kronologis `runs/015-phase5-split`, dengan purge
   1.440 bar, aturan celah 5 menit, dan ambang kuantil 33/67 dari train.
   Baris dan labelnya ada di `plan.csv`.
2. `phase5_scores baseline` melatih softmax regression yang sama dengan
   `runs/019-phase5-baseline` (train 2012–2018, normalisasi train-only),
   lalu memprediksi baris rencana itu. 15 parameter per horizon.
3. `train/kronos_compare.py` menjalankan Kronos-mini (MIT, 4.108.032
   parameter, bobot tidak disimpan di repo) di CPU dengan konteks 512 bar.
   Kronos memberi ramalan titik, jadi setiap baris dijalankan 4 kali
   (T=1,0, top_p=0,9) dan setiap jalur menjadi satu label kelas;
   probabilitas kelas adalah bagian jalur di kelas itu.
4. `phase5_scores score` menghitung metrik dengan fungsi yang sama untuk
   kedua model, pada baris yang sama.

Perintah:

```bash
cargo run --release -p jeumpa-market --example phase5_scores -- plan  data/btcusd-bitstamp-1min/btcusd_1-min_data.csv runs/020-kronos-comparison 300
cargo run --release -p jeumpa-market --example phase5_scores -- baseline data/btcusd-bitstamp-1min/btcusd_1-min_data.csv runs/020-kronos-comparison/baseline 5,60
python3 train/kronos_compare.py --out runs/020-kronos-comparison/kronos-mini --horizons 5 --rows 300 --paths 4 --chunk 6
python3 train/kronos_compare.py --out runs/020-kronos-comparison/kronos-mini --horizons 60 --rows 40 --paths 4 --chunk 4
cargo run --release -p jeumpa-market --example phase5_scores -- score data/btcusd-bitstamp-1min/btcusd_1-min_data.csv runs/020-kronos-comparison/baseline runs/020-kronos-comparison/baseline
cargo run --release -p jeumpa-market --example phase5_scores -- score data/btcusd-bitstamp-1min/btcusd_1-min_data.csv runs/020-kronos-comparison/kronos-mini runs/020-kronos-comparison/kronos-mini
```

Dataset: Bitstamp BTC/USD 1 menit (Kaggle, CC BY-SA 4.0), SHA256
`1ad97b18…ef4a`, 6.540.184 bar setelah pembersihan. Hasil lengkap:
`baseline/metrics.json` dan `kronos-mini/metrics.json` di direktori ini.

## Hasil

Horizon 5 menit, 297–300 baris test:

| Model | Baris | Brier | NLL | ECE | Akurasi |
|---|---:|---:|---:|---:|---:|
| softmax regression | 300 | 0,6076 | 1,0152 | 0,1154 | 0,5233 |
| Kronos-mini | 297 | 0,6191 | 5,1433 | 0,1684 | 0,5556 |

Horizon 60 menit, 40–300 baris test:

| Model | Baris | Brier | NLL | ECE | Akurasi |
|---|---:|---:|---:|---:|---:|
| softmax regression | 300 | 0,6068 | 1,0139 | 0,1298 | 0,5100 |
| Kronos-mini | 40 | 0,8500 | 9,4146 | 0,3063 | 0,4250 |

Horizon 1.440 menit: belum dijalankan.

## Cara membaca angka ini

- **NLL Kronos tinggi karena distribusinya kasar, bukan karena tebakannya
  acak rekor.** Dengan 4 jalur, probabilitas hanya bisa bernilai 0; 0,25;
  0,5; 0,75; atau 1. Satu jalur saja yang jatuh di kelas benar sudah cukup
  untuk menghukum NLL dengan `ln(1e-12)`. Akurasi 0,5556 pada horizon 5
  menit memang lebih tinggi daripada 0,5233, tetapi selisih 0,032 pada 297
  baris berada di dalam galat baku (~0,029). Yang lebih jelas: pada horizon
  60 menit Kronos juga kalah akurasi (0,4250 versus 0,5100).
- **Brier 0,85 pada horizon 60 menit menandakan distribusi yang terlalu
  sempit.** Model 4 jalur sering memberi 0 atau 1 untuk semua kelas.
- **Cakupan berbeda.** Baseline diprediksi pada 300 baris; Kronos dipakai
  pada 297 baris (5 menit) dan 40 baris (60 menit) karena biaya CPU.
  Angka Kronos pada horizon 60 menit berasal dari 40 baris, jadi tidak
  sekuat angka baseline.
- **Tidak sebanding soal data latih.** Kronos sudah melihat data pasar
  sampai sekitar 2025, sedangkan baseline hanya dilatih pada 2012–2018.
  Jadi ini bukan uji generalisasi; ini "model siap pakai versus baseline
  sederhana", dan baseline tetap menang pada kualitas probabilitas.

## Batas

- Satu model luar, satu ukuran (Kronos-mini). Kronos-small dan Kronos-base
  tidak dijalankan.
- Empat jalur per baris. Jumlah jalur menaikkan kehalusan distribusi; angka
  ini belum diulang dengan 16 atau 32 jalur.
- CPU 4 vCPU, tanpa GPU. Horizon 1.440 menit butuh 1.440 langkah
  autoregresif per jalur; itu tidak muat di anggaran waktu mesin uji.
- Belum ada spread, fee, slippage, atau latency; belum ada regime atau
  drift. Semua itu tetap terbuka di Gate 5.
- Satu sampel baris per horizon (300 dan 40 baris). Interval kepercayaan
  belum dihitung.
