# 020 — Kronos-mini versus baseline Fase 5

Tanggal: 12 Desember 2026, diperbarui 14 Desember 2026

Pertanyaan: apakah Kronos, model fondasi K-line, lebih baik daripada
baseline sederhana Jeumpa pada target dan split yang sama?

Jawaban singkat (diperbarui dengan 16 jalur pada horizon 5 menit):
**sebagian.** Pada horizon 5 menit dengan 16 jalur sampel, Kronos-mini
menang pada Brier (0,5670 versus 0,6076), ECE (0,1120 versus 0,1154), dan
akurasi (0,5892 versus 0,5233), tetapi NLL-nya masih lebih buruk (2,2811
versus 1,0152). Pada horizon 60 menit, yang masih dijalankan dengan 4 jalur,
semua metrik Kronos lebih buruk. Horizon 1.440 menit diukur kemudian pada
sampel kecil di `runs/026-kronos-1440/`: 2 dari 4 baris, dua jalur, Brier
1,0000 / NLL 13,8155 / ECE 0,5000 / akurasi 0,5000 versus baseline 0,5633 /
0,9532 / 0,3292 / 0,7500 pada 4 baris.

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
   Kronos memberi ramalan titik, jadi setiap baris dijalankan `--paths` kali
   (T=1,0, top_p=0,9) dan setiap jalur menjadi satu label kelas;
   probabilitas kelas adalah bagian jalur di kelas itu.
4. `phase5_scores score` menghitung metrik dengan fungsi yang sama untuk
   kedua model, pada baris yang sama.

Perintah:

```bash
cargo run --release -p jeumpa-market --example phase5_scores -- plan  data/btcusd-bitstamp-1min/btcusd_1-min_data.csv runs/020-kronos-comparison 300
cargo run --release -p jeumpa-market --example phase5_scores -- baseline data/btcusd-bitstamp-1min/btcusd_1-min_data.csv runs/020-kronos-comparison/baseline 5,60
python3 train/kronos_compare.py --out runs/020-kronos-comparison/kronos-mini --horizons 5  --rows 300 --paths 4  --chunk 6
python3 train/kronos_compare.py --out runs/020-kronos-comparison/kronos-mini --horizons 60 --rows 40  --paths 4  --chunk 4
python3 train/kronos_compare.py --out runs/020-kronos-comparison/kronos-mini-16 --plan runs/020-kronos-comparison/plan.csv --horizons 5 --rows 300 --paths 16 --chunk 6
cargo run --release -p jeumpa-market --example phase5_scores -- score data/btcusd-bitstamp-1min/btcusd_1-min_data.csv runs/020-kronos-comparison/baseline runs/020-kronos-comparison/baseline
cargo run --release -p jeumpa-market --example phase5_scores -- score data/btcusd-bitstamp-1min/btcusd_1-min_data.csv runs/020-kronos-comparison/kronos-mini runs/020-kronos-comparison/kronos-mini
cargo run --release -p jeumpa-market --example phase5_scores -- score data/btcusd-bitstamp-1min/btcusd_1-min_data.csv runs/020-kronos-comparison/kronos-mini-16 runs/020-kronos-comparison/kronos-mini-16
```

Dataset: Bitstamp BTC/USD 1 menit (Kaggle, CC BY-SA 4.0), SHA256
`1ad97b18…ef4a`, 6.540.184 bar setelah pembersihan. Hasil lengkap:
`baseline/metrics.json`, `kronos-mini/metrics.json` (4 jalur), dan
`kronos-mini-16/metrics.json` (16 jalur) di direktori ini.

## Hasil

Horizon 5 menit, 297–300 baris test:

| Model | Jalur | Baris | Brier | NLL | ECE | Akurasi |
|---|---:|---:|---:|---:|---:|---:|
| softmax regression | — | 300 | 0,6076 | 1,0152 | 0,1154 | 0,5233 |
| Kronos-mini | 4 | 297 | 0,6191 | 5,1433 | 0,1684 | 0,5556 |
| Kronos-mini | 16 | 297 | 0,5670 | 2,2811 | 0,1120 | 0,5892 |

Horizon 60 menit, 40–300 baris test:

| Model | Jalur | Baris | Brier | NLL | ECE | Akurasi |
|---|---:|---:|---:|---:|---:|---:|
| softmax regression | — | 300 | 0,6068 | 1,0139 | 0,1298 | 0,5100 |
| Kronos-mini | 4 | 40 | 0,8500 | 9,4146 | 0,3063 | 0,4250 |

Horizon 1.440 menit: dijalankan pada 14 Desember 2026 dengan sampel kecil,
lihat `runs/026-kronos-1440/`. Empat baris direncanakan; Kronos selesai pada
dua baris dengan dua jalur per baris (Brier 1,0000, NLL 13,8155, ECE
0,5000, akurasi 0,5000), sedangkan baseline mendapat keempat baris (0,5633,
0,9532, 0,3292, 0,7500). Horizon itu butuh `--rollout-blocks` karena satu
panggilan Kronos hanya men-decode `max_context` langkah.

Jalur 16 dipakai pada 297 baris yang sama dengan jalur 4 (baris rencana
yang sama, kelas seimbang: 79 `down`, 157 `flat`, 61 `up`, cakupan 0,99).
Biayanya 3.435 detik untuk 297 baris, sekitar 11,6 detik per baris di 4
vCPU.

## Cara membaca angka ini

- **Jalur lebih banyak memperhalus distribusi, dan itu menolong.** Dengan 4
  jalur, probabilitas hanya bisa bernilai 0; 0,25; 0,5; 0,75; atau 1. Dengan
  16 jalur, grid-nya 0; 0,0625; …; 1. Brier turun 0,6191 → 0,5670, ECE
  0,1684 → 0,1120, dan NLL 5,1433 → 2,2811, karena satu jalur yang salah
  tidak lagi langsung berarti probabilitas 0 untuk kelas benar. NLL tetap
  di atas baseline (1,0152) karena jalur Kronos masih sering sepakat pada
  satu kelas.
- **Akurasi 0,5892 pada 16 jalur** memang lebih tinggi daripada 0,5233,
  selisih 0,066 pada 297 baris berada di sekitar dua galat baku (~0,029),
  jadi ini indikasi, bukan bukti kuat. Pada horizon 60 menit dengan 4 jalur,
  Kronos kalah akurasi (0,4250 versus 0,5100).
- **Brier 0,85 pada horizon 60 menit menandakan distribusi yang terlalu
  sempit.** Model 4 jalur sering memberi 0 atau 1 untuk semua kelas. Angka
  itu belum diulang dengan 16 jalur karena biayanya 40 baris × 16 jalur.
- **Cakupan berbeda.** Baseline diprediksi pada 300 baris; Kronos dipakai
  pada 297 baris (5 menit) dan 40 baris (60 menit) karena biaya CPU.
  Angka Kronos pada horizon 60 menit berasal dari 40 baris, jadi tidak
  sekuat angka baseline.
- **Tidak sebanding soal data latih.** Kronos sudah melihat data pasar
  sampai sekitar 2025, sedangkan baseline hanya dilatih pada 2012–2018.
  Jadi ini bukan uji generalisasi; ini "model siap pakai versus baseline
  sederhana".

## Batas

- Satu model luar, satu ukuran (Kronos-mini). Kronos-small dan Kronos-base
  tidak dijalankan.
- 16 jalur hanya untuk horizon 5 menit. Horizon 60 menit masih 4 jalur dan
  horizon 1.440 menit 2 jalur, jadi tiga horizon itu tidak dibandingkan
  dengan anggaran sampel yang sama. 32 jalur belum dijalankan.
- CPU 4 vCPU, tanpa GPU. Horizon 1.440 menit butuh 1.440 langkah
  autoregresif per jalur; pada `runs/026-kronos-1440/` satu baris dengan dua
  jalur butuh 251–460 detik, jadi hanya dua baris yang dijalankan.
- Belum ada spread, fee, slippage, atau latency; belum ada regime atau
  drift. Semua itu tetap terbuka di Gate 5.
- Satu sampel baris per horizon (300 dan 40 baris). Interval kepercayaan
  belum dihitung.
