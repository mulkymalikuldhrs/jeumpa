# Membandingkan model lain dengan baseline Jeumpa

Dokumen ini menjelaskan satu jalur skor yang dipakai semua pembanding luar:
Kronos, Kev, Jev, Laya, dan model lain. Tujuannya satu: angka dari model
berbeda harus dihitung dari baris, label, dan definisi metrik yang sama.

## Kontrak dua berkas

Model luar tidak menyentuh data label. Ia hanya menulis dua berkas di satu
direktori:

```text
predictions.csv   horizon_minutes,timestamp_unix,p_down,p_flat,p_up
model.json        {"name": ..., "version": ..., "license": ..., "source": ...}
```

`timestamp_unix` dan `horizon_minutes` harus berasal dari `plan.csv`.
Baris di luar rencana diabaikan dan dihitung di `prediction_rows.unknown`.

## Tiga langkah

```bash
# 1. Tentukan baris test berlabel dan ambang kuantil train.
cargo run --release -p jeumpa-market --example phase5_scores -- \
  plan data/btcusd-bitstamp-1min/btcusd_1-min_data.csv runs/020-kronos-comparison 300

# 2. Jalankan model luar, yang hanya menulis predictions.csv + model.json.
python3 train/kronos_compare.py --out runs/020-kronos-comparison/kronos-mini

# 3. Hitung Brier, NLL, ECE, dan akurasi untuk baris yang terprediksi.
cargo run --release -p jeumpa-market --example phase5_scores -- \
  score data/btcusd-bitstamp-1min/btcusd_1-min_data.csv \
  runs/020-kronos-comparison/kronos-mini runs/020-kronos-comparison/kronos-mini
```

Langkah 1 dan 3 memakai `jeumpa-market` dan `jeumpa-decide`: split
kronologis ADR-0007, purge 1.440 bar, aturan celah 5 menit, kuantil 33/67
dari train, dan metrik yang sama dengan `runs/019-phase5-baseline/`. Jadi
angka pembanding dan angka baseline bisa diletakkan di tabel yang sama.

`plan` mengambil baris test berjarak seragam (bukan acak) supaya hasilnya
bisa dibuat ulang. Langkah 3 melaporkan `coverage`, yaitu bagian baris
rencana yang benar-benar diprediksi. Angka dengan cakupan rendah tetap
dilaporkan, tetapi harus disebut bersama cakupannya.

## Daftar pembanding

`configs/comparators.yaml` memuat asal, versi, lisensi, jumlah parameter,
dan bukti tiap pembanding. Ringkasnya:

| Model | Lisensi | Parameter | Status | Bukti |
|---|---|---:|---|---|
| softmax regression (baseline) | Apache-2.0 | 15 | terukur | `runs/019-phase5-baseline/` |
| Kronos-mini | MIT | 4,1 M | terukur, kalah pada Brier/NLL/ECE | `runs/020-kronos-comparison/` |
| NCM (repo ini) | Apache-2.0 | 3.472 | terukur, tidak lulus | `runs/004-ncm-baseline/` |
| Laya | Apache-2.0 | 421 M (checkpoint) | terukur, kolaps | `runs/007-laya-comparison/` |
| Kev | Apache-2.0 | 0,8–27 B | belum diukur | — |
| Jev | layanan berbayar | tidak diketahui | belum diukur | — |

## Hasil pertama (Kronos-mini, 12 Desember 2026)

| Horizon | Model | Baris | Brier | NLL | ECE | Akurasi |
|---|---|---:|---:|---:|---:|---:|
| 5 menit | baseline | 300 | 0,6076 | 1,0152 | 0,1154 | 0,5233 |
| 5 menit | Kronos-mini | 297 | 0,6191 | 5,1433 | 0,1684 | 0,5556 |
| 60 menit | baseline | 300 | 0,6068 | 1,0139 | 0,1298 | 0,5100 |
| 60 menit | Kronos-mini | 40 | 0,8500 | 9,4146 | 0,3063 | 0,4250 |

Baseline menang pada Brier, NLL, dan ECE di kedua horizon. Akurasi Kronos
lebih tinggi pada 5 menit, tetapi selisih 0,032 pada 297 baris berada di
dalam galat baku. Rincian dan batas: `runs/020-kronos-comparison/REPORT.md`.

## Kronos: cara angkanya dibuat

`train/kronos_compare.py` menjalankan Kronos dengan PyTorch di CPU:

1. Konteks 512 bar OHLCV sebelum `t`; baris yang konteksnya melewati celah
   lebih dari 5 menit dilewati.
2. `pred_len` sama dengan horizon.
3. Kronos mengembalikan ramalan titik, bukan distribusi. Karena itu setiap
   baris dijalankan `--paths` kali (T=1,0, top_p=0,9), dan tiap jalur
   menghasilkan satu label kelas di `t+H`. Probabilitas kelas = bagian jalur
   yang jatuh di kelas itu.
4. `--max-seconds` menghentikan skrip dengan rapi; jalankan ulang dan baris
   yang sudah ada dilewati.

Batas yang harus disebut bersama angkanya:

- Distribusi itu berasal dari sampel Monte Carlo, bukan dari model yang
  dilatih untuk mengeluarkan probabilitas. Kalibrasinya belum diuji.
- Kronos dilatih pada data pasar sampai beberapa waktu sebelum 2026. Ia
  mungkin sudah melihat 2022–2025, sedangkan baseline di repo ini hanya
  dilatih pada 2012–2018. Perbandingan ini bukan uji generalisasi yang adil;
  ia mengukur "model siap pakai versus baseline sederhana".
- Biaya CPU: satu baris-horizon butuh beberapa detik. Horizon 1.440 menit
  dengan 1.440 langkah autoregresif tidak dijalankan di mesin 2 vCPU.
- Belum ada spread, fee, slippage, atau latency di skor mana pun.

## Menambah model lain

Cukup buat direktori dengan `predictions.csv` dan `model.json`, lalu
jalankan langkah 3. Tidak perlu mengubah kode Rust. Untuk model yang
berbicara HTTP (Kev, Jev), panggil `POST /v1/systemone` di `jeumpa-serve`
atau kirim pertanyaan ke server model itu, lalu tulis hasilnya ke kelima
kolom yang sama.
