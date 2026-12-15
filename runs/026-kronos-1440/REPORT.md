# 026 — Kronos-mini pada horizon 1.440 menit (sampel kecil)

Tanggal: 14 Desember 2026

Pertanyaan: apakah Kronos-mini bisa diukur pada horizon 1.440 menit di mesin
uji ini, dan berapa angkanya?

Jawaban singkat: **bisa, tetapi hanya 2 dari 4 baris rencana, dan hasilnya
lebih buruk daripada baseline.** Kedua ramalan jatuh ke kelas `flat`, jadi
satu baris benar dan satu baris salah. Angka ini bukti kelayakan jalan,
bukan bukti kemampuan model.

## Cakupan

| Hal | Nilai |
|---|---|
| Baris rencana horizon 1.440 | 4 |
| Baris Kronos yang selesai | 2 (cakupan 0,5) |
| Jalur per baris | 2 |
| Baris baseline horizon 1.440 | 4 (cakupan 1,0) |
| Konteks per blok | 512 menit |
| Blok per baris | 3 (512 + 512 + 416 menit) |
| Waktu per baris | 251–460 detik (4 vCPU, tanpa GPU) |

## Hasil

Horizon 1.440 menit, baris yang sama dari `plan.csv`:

| Model | Baris | Brier | NLL | ECE | Akurasi |
|---|---:|---:|---:|---:|---:|
| softmax regression (baseline) | 4 | 0,5633 | 0,9532 | 0,3292 | 0,7500 |
| Kronos-mini | 2 | 1,0000 | 13,8155 | 0,5000 | 0,5000 |

Kelas sebenarnya: satu `up`, satu `flat`. Kronos memberi `p_flat` = 1,0 pada
kedua baris, jadi baris `flat` benar dan baris `up` salah. NLL besar karena
probabilitas kelas benar bernilai 0 dan dihitung dengan epsilon 1e-12
(`ln(1e-12)` = 27,63 pada baris yang salah, 0 pada baris yang benar).

File: `baseline/metrics.json` dan `kronos-mini/metrics.json`. Setiap berkas
memuat `coverage` per horizon, `class_counts`, dan definisi metrik.

## Cara angka ini dibuat

```bash
cargo run --release -p jeumpa-market --example phase5_scores -- plan \
  data/btcusd-bitstamp-1min/btcusd_1-min_data.csv runs/026-kronos-1440 4
cargo run --release -p jeumpa-market --example phase5_scores -- baseline \
  data/btcusd-bitstamp-1min/btcusd_1-min_data.csv runs/026-kronos-1440/baseline 1440
python3 train/kronos_compare.py --csv data/btcusd-bitstamp-1min/btcusd_1-min_data.csv \
  --plan runs/026-kronos-1440/plan.csv --out runs/026-kronos-1440/kronos-mini \
  --horizons 1440 --rows 2 --paths 2 --chunk 1 --rollout-blocks \
  --max-seconds 900 --kronos-repo /tmp/Kronos
cargo run --release -p jeumpa-market --example phase5_scores -- score \
  data/btcusd-bitstamp-1min/btcusd_1-min_data.csv \
  runs/026-kronos-1440/kronos-mini runs/026-kronos-1440/kronos-mini
```

`train/kronos_compare.py` mendapat opsi `--rollout-blocks`. Alasannya:
`KronosPredictor` hanya men-decode `max_context` langkah terakhir, jadi
`pred_len` 1.440 dengan konteks 512 gagal dengan galat bentuk
`(512, 6)` versus `(1440, 6)`. Mode blok menjalankan 512 menit, lalu
memakai ramalan blok itu sebagai konteks blok berikutnya sampai 1.440
menit. Ini rollout, bukan satu ramalan panjang.

Bobot Kronos-mini (MIT) diunduh dari Hugging Face, tidak disimpan di repo.
Torch 2.15.0+cpu, pandas 3.1.2.

## Cara membaca angka ini

- **Sampel sangat kecil.** Dua baris, dua jalur. Brier, NLL, ECE, dan
  akurasi di tabel ini hanya menggambarkan dua kejadian, bukan perkiraan
  performa. Interval kepercayaan tidak dihitung.
- **Distribusi kasarnya bukan cacat hitung.** Dua jalur hanya bisa memberi
  0; 0,5; atau 1. Dua jalur yang sepakat membuat `p_flat` = 1 dan
  probabilitas kelas lain 0, sehingga NLL meledak. Itu sifat metode
  Monte Carlo dengan 2 jalur, bukan sifat Kronos.
- **Rollout menambah pergeseran.** Blok kedua dan ketiga berjalan di atas
  ramalan, bukan harga sungguhan, jadi galat bisa menumpuk. Angka 5 dan 60
  menit di `runs/020-kronos-comparison/` memakai satu panggilan tanpa
  rollout, jadi jangan dibandingkan langsung.
- **Tidak sebanding soal data latih.** Kronos sudah melihat pasar sampai
  sekitar 2025; baseline hanya dilatih pada 2012–2018.
- **Cakupan dilaporkan, bukan disembunyikan.** Baseline mendapat 4 baris,
  Kronos 2 baris. Dua baris sisanya tidak dijalankan karena biaya CPU.

## Batas

- Satu model luar, satu ukuran (Kronos-mini, 4.108.032 parameter), CPU 4
  vCPU tanpa GPU.
- Dua jalur per baris; belum diulang dengan 8, 16, atau 32 jalur.
- Hanya horizon 1.440 menit yang dijalankan di direktori ini; horizon 5 dan
  60 menit yang direncanakan di `plan.csv` tidak diprediksi.
- Belum ada spread, fee, slippage, latency, regime, atau drift. Gate 5
  tetap terbuka.
