# Laporan Fase 5 — split kronologis dan uji anti-lookahead (Bitstamp 1 menit)

- Tanggal: 2026-12-08
- Tahap: ADR-0007 §2–§5, Fase 5 (split kronologis dan anti-lookahead)
- Perangkat: CPU x86-64, Linux, build `--release`, 5 detik untuk 6,5 juta bar
- Perintah: `./scripts/phase5-split.sh` (default `OUT=runs/015-phase5-split`)
- Bukti: `runs/015-phase5-split/summary.json` (6,3 KB)
- Kode: `crates/jeumpa-market/src/lib.rs` (13 tes unit) dan
  `crates/jeumpa-market/examples/phase5_split.rs`

## Kenapa run ini ada

ADR-0007 sudah menetapkan dataset, target, horizon, dan split per tahun,
tetapi belum ada split yang tercatat maupun uji anti-lookahead. Tanpa
keduanya, setiap angka model Fase 5 berikutnya tidak bisa dipercaya: split
acak pada time-series membocorkan masa depan, dan fitur yang membaca satu
bar ke depan cukup untuk membuat hasil terlihat bagus. Run ini menutup dua
celah itu sebelum ada model yang diklaim.

## Metode

1. **Pembersihan.** Bar dengan `Volume == 0` dan OHLC identik dibuang
   sebagai pengisian (ADR-0007 §2). Tidak ada interpolasi.
2. **Split kronologis per tahun kalender** persis seperti ADR-0007 §5:
   train 2012–2018, validation 2019, probability-calibration 2020,
   conformal-calibration 2021, test 2022 sampai akhir data. Setiap bar
   masuk tepat satu peran.
3. **Embargo satu hari (1.440 bar) di ujung setiap peran**, sesuai §5,
   sehingga label terpanjang (1.440 menit) tetap berada di dalam peran
   asalnya. Tanpa embargo, label train terakhir memakai close dari 2019.
4. **Aturan celah.** Horizon yang melewati celah antar-bar lebih dari 5
   menit dibuang (§2). Diuji dengan pencarian `next_big_gap` O(1) per
   baris, bukan pemindaian horizon.
5. **Uji anti-lookahead** dicatat satu per satu di `summary.json`:
   timestamp naik ketat; peran bersambung dan tidak tumpang tindih; indeks
   label di dalam peran; fitur pada `t` identik dihitung pada deret penuh
   dan pada potongan yang berakhir di `t`; fitur tidak berubah ketika
   seluruh close setelah `t` dikali 3; dan label **memang** berubah ketika
   `close(t + H)` diubah.

## Target dan horizon (sesuai ADR-0007 §3–§4)

- **Target:** `r(t, H) = ln(close(t + H) / close(t))`, unit return log
  tanpa dimensi, `H` dalam bar 1 menit. Prediksi dibuat pada penutupan bar
  `t` dan fitur hanya boleh memakai bar dengan indeks ≤ `t`;
  `close(t + H)` adalah label dan tidak pernah menjadi fitur.
- **Kelas:** `down` bila `r < q33`, `flat` bila `q33 ≤ r ≤ q67`, `up`
  bila `r > q67`, dengan `q33`/`q67` dari label **train saja**.
- **Horizon:** 5, 60, dan 1.440 menit. Gate 5 dinilai pada `H = 60`.

## Hasil — dataset

| Properti | Nilai |
|---|---:|
| Baris data (tanpa header) | 7.852.603 |
| Dibuang (volume 0, OHLC identik) | 1.312.419 |
| Dipertahankan | 6.540.184 |
| Baris invalid | 0 |
| SHA256 | `1ad97b18…fef4a`, sama dengan `configs/datasets.yaml` |
| Rentang setelah pembersihan | 2012-01-01 04:16 – 2026-12-06 04:43 UTC |

Baris paling awal (00:01–04:15 pada 2012-01-01) semuanya bar pengisian
volume 0, jadi deret yang dipakai mulai 04:16. Itu sebabnya rentang di
laporan ini lebih sempit daripada `time_range` di config, yang mencatat
berkas mentah.

## Hasil — batas split

| Peran | Baris | Mulai | Selesai |
|---|---:|---|---|
| train | 2.458.489 | 2012-01-01 04:16 | 2018-12-31 23:59 |
| validation | 508.339 | 2019-01-01 00:00 | 2019-12-31 23:59 |
| probability_calibration | 518.894 | 2020-01-01 00:00 | 2020-12-31 23:59 |
| conformal_calibration | 521.938 | 2021-01-01 00:00 | 2021-12-31 23:59 |
| test | 2.532.524 | 2022-01-01 00:00 | 2026-12-06 04:43 |

Test kini mencakup bear 2022, pemulihan 2023–2024, dan 2025–2026, jadi
laporan per rezim mungkin dilakukan tanpa memindahkan batas.

## Hasil — horizon

Ambang kelas dihitung dari label **train** saja, per horizon. Jumlah baris
adalah yang tersisa setelah embargo 1.440 bar dan aturan celah.

| Horizon | Baris berlabel | Dibuang embargo | Dibuang celah >5 mnt | q33 | q67 |
|---:|---:|---:|---:|---:|---:|
| 5 menit | 6.417.611 | 7.200 | 115.373 | −0,000586 | +0,000697 |
| 60 menit | 6.051.542 | 7.200 | 481.442 | −0,002018 | +0,002576 |
| 1440 menit | 4.887.557 | 7.200 | 1.645.427 | −0,013791 | +0,022847 |

Komposisi kelas bergeser menurut waktu; split kronologis memang tidak
menyeimbangkan kelas. Contoh horizon 60 menit:

| Peran | down | flat | up |
|---|---:|---:|---:|
| train | 654.635 | 674.472 | 654.635 |
| validation | 136.859 | 247.386 | 121.976 |
| probability_calibration | 142.804 | 238.143 | 135.942 |
| conformal_calibration | 187.505 | 155.109 | 177.399 |
| test | 640.579 | 1.343.592 | 540.506 |

Kelas `flat` pada test jauh lebih besar daripada train karena ambangnya
tetap dari 2012–2018, sementara volatilitas 2022–2026 lebih rendah
terhadap ambang itu. Ini pergeseran yang harus dilaporkan per rezim, bukan
diperbaiki dengan mengatur ulang ambang pada test.

## Hasil — uji anti-lookahead

| Uji | Hasil | Dasar |
|---|---|---|
| `timestamps_strictly_increasing` | lulus | setiap timestamp lebih besar dari sebelumnya |
| `splits_contiguous_and_disjoint` | lulus | peran bersambung; total baris = 6.540.184 |
| `label_index_inside_own_split` | lulus | embargo 1.440 bar per peran |
| `features_prefix_invariant` | lulus | 65 indeks: fitur pada deret penuh = fitur pada potongan berakhir `t` |
| `features_ignore_future_bars` | lulus | 3 indeks: close setelah `t` dikali 3, fitur tidak berubah |
| `label_reads_close_at_horizon` | lulus | indeks 1000: label berubah saat `close(t+5)` dikali 1,5 |

Tes unit di crate menegakkan aturan yang sama pada deret kecil buatan.
Tiga bug tertangkap sebelum run ini dan sudah diperbaiki: purge yang salah
memakai `min(end, n − H)` sehingga label bisa keluar peran, batas celah
yang salah satu bar, dan fixture tahun yang salah 17 hari.

## Yang bisa dan tidak bisa disimpulkan

- **Bisa:** split kronologis lima peran untuk dataset yang dipin, dengan
  batas tahun eksplisit, tanpa bar yang dipakai dua kali, tanpa label yang
  menyeberang peran, dan tanpa fitur yang membaca masa depan.
- **Belum bisa:** apa pun tentang kualitas prediksi. Belum ada model,
  baseline per horizon, normalisasi train-only yang diuji, biaya
  spread/fee/slippage, atau pembanding Kronos. Gate 5 tetap `[ ]`.
- **Batas metode:** aturan celah 5 menit adalah pilihan ADR, bukan hasil
  pengukuran. Horizon 1.440 menit kehilangan 1,50 juta dari 2,46 juta
  baris train karena celah, sehingga perbandingan antar-horizon memakai
  jumlah baris yang berbeda. Dataset hanya satu bursa dan satu pasangan.

## Cara replay

```bash
./scripts/phase5-split.sh
```

Skrip menulis ulang `runs/015-phase5-split/summary.json`; nilai yang sama
diharapkan karena tidak ada RNG, jam, atau jaringan di jalur ini.
