# 027 — Kev-0.8B pada horizon 1.440 menit

Tanggal: 14 Desember 2026

Pertanyaan: kalau Kev-0.8B (Apache-2.0) dijalankan pada baris `plan.csv` yang
sama dengan Kronos dan baseline, berapa angkanya, dan seberapa jauh cakupannya?

Jawaban singkat: **Kev paling terkalibrasi dari ketiganya pada 2 baris yang
sama, tetapi akurasinya 0,5 dan Brier-nya lebih buruk daripada baseline.**
Ini uji model siap pakai di luar domain latihnya, bukan model yang dilatih
untuk tugas ini.

## Cakupan

| Hal | Nilai |
|---|---|
| Baris rencana horizon 1.440 | 4 |
| Baris Kev yang selesai | 2 (cakupan 0,5) |
| Baris yang sama dengan Kronos | ya (baris 1 dan 2 `plan.csv`) |
| Baris baseline horizon 1.440 | 4 (cakupan 1,0) |
| Bar yang dilihat Kev | 32 bar terakhir (1.440 tidak diminta; lihat batas) |
| Token dokumen | 2.085 dan 2.089 |
| Waktu | 515 detik untuk 2 baris (4 vCPU, tanpa GPU) |

## Hasil

Horizon 1.440 menit, baris `plan.csv` yang sama:

| Model | Baris | Brier | NLL | ECE | Akurasi |
|---|---:|---:|---:|---:|---:|
| softmax regression (baseline) | 4 | 0,5633 | 0,9532 | 0,3292 | 0,7500 |
| Kronos-mini | 2 | 1,0000 | 13,8155 | 0,5000 | 0,5000 |
| Kev-0.8B | 2 | 0,6419 | 1,0859 | 0,0051 | 0,5000 |

Ramalan Kev pada dua baris itu:

| Baris | Label | p_down | p_flat | p_up | Argmax |
|---|---|---:|---:|---:|---|
| 1 | `up` | 0,2860 | 0,4935 | 0,2205 | `flat` (salah) |
| 2 | `flat` | 0,2606 | 0,5168 | 0,2226 | `flat` (benar) |

Kev tidak pernah yakin: probabilitas tertinggi hanya 0,52. Karena itu ECE-nya
sangat kecil (0,0051) sekaligus akurasinya 0,5. Baseline dengan 4 baris
mencapai akurasi 0,75, tetapi ECE-nya 0,3292.

Bukti: `kev-0.8b/metrics.json` (Brier, NLL, ECE, akurasi, cakupan, jumlah
kelas) dan `kev-0.8b/predictions.csv`.

## Cara angka ini dibuat

```bash
/tmp/kv2/bin/python train/kev_compare.py \
  --csv data/btcusd-bitstamp-1min/btcusd_1-min_data.csv \
  --plan runs/026-kronos-1440/plan.csv \
  --out runs/027-kev-1440/kev-0.8b \
  --horizons 1440 --rows 2 --device cpu --dtype bf16 --max-context 32
cargo run --release -p jeumpa-market --example phase5_scores -- score \
  data/btcusd-bitstamp-1min/btcusd_1-min_data.csv \
  runs/027-kev-1440/kev-0.8b runs/027-kev-1440/kev-0.8b
```

`train/kev_compare.py` memakai paket `kev` (Apache-2.0) dan
`LocalPredictor`: 32 bar terakhir ditulis sebagai dokumen teks, lalu satu
pertanyaan `choice` dengan opsi `down`, `flat`, dan `up` beserta ambang
kuantil train. Satu forward pass per baris, tanpa sampling.

Bobot: `jaredpalmer/kev-0.8b` (LoRA + kepala) di atas
`Qwen/Qwen3.5-0.8B-Base`, 752.917.824 parameter, suhu 2,351. Diunduh dari
Hugging Face, tidak disimpan di repo.

## Batas

- **Dua baris saja.** Sama seperti Kronos: 2 dari 4 baris rencana. Brier,
  NLL, ECE, dan akurasi di sini hanya menggambarkan dua kejadian.
- **Konteks 32 bar, bukan 512.** 512 bar menjadi 28.865 token, jauh di atas
  konteks tervalidasi Kev-0.8B (8.192 token). Bahkan 64 bar tidak muat dalam
  batas bawaan 384 token; 32 bar dipakai supaya tetap di bawah 8.192.
- **bf16, bukan jalur fp32.** Angka resmi Kev memakai fp32; bf16 dipakai di
  sini karena mesin 8 GiB. Probabilitas bisa bergeser sekitar 0,01.
- **Di luar domain.** Kev dilatih pada dokumen bahasa Inggris dan pertanyaan
  bertipe, bukan deret harga. Angka ini mengukur model siap pakai pada tugas
  baru, bukan model yang disesuaikan.
- **Tidak sebanding soal data latih.** Kev dan basisnya melihat teks
  publik, baseline hanya dilatih pada 2012–2018.
- Belum ada spread, fee, slippage, latency, regime, atau drift. Gate 5 tetap
  terbuka.
