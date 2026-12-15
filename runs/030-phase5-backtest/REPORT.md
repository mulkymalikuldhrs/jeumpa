# Laporan Fase 5 — backtest biaya, laporan per rezim, dan drift (Bitstamp 1 menit)

- Tanggal: 2026-12-15
- Tahap: ADR-0007 §7, Gate 5 (lanjutan setelah Gate 3)
- Perangkat: CPU x86-64, Linux, build `--release`
- Perintah: `./scripts/phase5-backtest.sh` (default `OUT=runs/030-phase5-backtest`)
- Bukti: `runs/030-phase5-backtest/metrics.json`
- Kode: `crates/jeumpa-market/examples/phase5_backtest.rs`,
  `crates/jeumpa-market/src/backtest.rs` (4 tes unit),
  `configs/phase5-backtest.yaml`
- Basis: commit `3a0795c`; hanya `jeumpa-market` yang ditambah. Jalur
  keputusan Fase 6 (`jeumpa-serve`, `jeumpa-decide`) tidak diubah.

## Kenapa Gate 5, bukan Gate 4

Gate 4 (NCM) sudah diukur dan **dihentikan** di Tahap B: NLL dan Brier
lebih buruk dari baseline Gate 1, dan belum ada rancangan baru. Memulai
lagi tanpa rancangan baru akan mengulang percobaan yang sudah ditolak.
Gate 5 punya dataset terpin, split kronologis, baseline logistic, dan
pembanding Kronos/Kev yang sudah terukur; tiga kotak yang masih terbuka
adalah biaya backtest, metrik per rezim, dan drift/kegagalan model. Run
ini mengisi tiga kotak itu tanpa menyentuh jalur keputusan Fase 6.

## Metode

1. **Baseline sama dengan `runs/019-phase5-baseline/`.** Data, split lima
   peran, embargo 1.440 bar, aturan celah 5 menit, fitur empat angka,
   normalisasi train-only, ambang kuantil train, dan softmax regression
   15 parameter (500 epoch, learning rate 0,5, L2 0,001, seed 20261212)
   dipakai ulang. Angka test logistic yang dihasilkan identik dengan run
   019 sampai enam desimal.
2. **Ambang keyakinan dipilih di validation saja.** Kisi `0,50` sampai
   `0,90` (langkah 0,05) disimulasikan pada split validation dengan biaya
   dasar dan latency 1 bar. Ambang dipilih yang memberi
   `net_return_sum` tertinggi dengan sedikitnya 100 transaksi. Test tidak
   dipakai untuk memilih ambang.
3. **Eksekusi backtest.** Sinyal muncul di close bar `t`; masuk di close
   `t + latency`; keluar di close `t + latency + H`; posisi tidak
   tumpang tindih; stake tetap 1 unit per transaksi dan return dijumlahkan
   (bukan berbunga). Tidak ada biaya funding atau pinjam. Long bila
   `p_up >= ambang` dan `p_up > p_down`; short bila sebaliknya; selain itu
   datar. Backtest offline, tidak mengeksekusi order.
4. **Biaya.** Fee 20 bps per sisi + spread 1 bps per sisi + slippage 5 bps
   per sisi = 26 bps per sisi, 52 bps pulang-pergi. Jadwal resmi Bitstamp
   dibaca 2026-12-15 (`https://www.bitstamp.net/en/fee-schedule/`):
   pair standar taker 0,40% di bawah $10.000, 0,30% di atas $10.000, dan
   0,20% di atas $100.000 volume 30 hari. Jadi asumsi ADR 0,20% per sisi
   adalah tier > $100.000; tier ritel 0,30% dan 0,40% masuk tabel
   sensitivitas.
5. **Rezim dan drift.** Test 2022–2026 dipecah per tahun kalender. Setiap
   tahun mencatat Brier, NLL, ECE, akurasi, akurasi prior, porsi kelas
   `flat`, hasil backtest, dan bendera kegagalan
   (`ece_at_or_above_0.15`, `nll_worse_than_prior`,
   `accuracy_below_prior`, `backtest_net_return_non_positive`,
   `no_backtest_trades`).

## Hasil test — metrik probabilitas

| Horizon | Model | Sampel | Brier | NLL | ECE | Akurasi |
|---:|---|---:|---:|---:|---:|---:|
| 5 menit | prior | 2.530.478 | 0,663109 | 1,093302 | — | 0,514530 |
| 5 menit | logistic | 2.530.478 | 0,610266 | 1,019144 | 0,107590 | 0,525057 |
| 60 menit | prior | 2.524.677 | 0,662756 | 1,092775 | — | 0,532184 |
| 60 menit | logistic | 2.524.677 | 0,599719 | 1,004579 | 0,098223 | 0,538636 |
| 1.440 menit | prior | 2.428.438 | 0,660936 | 1,090058 | — | 0,623167 |
| 1.440 menit | logistic | 2.428.438 | 0,594806 | 0,995709 | 0,199265 | 0,619625 |

## Hasil backtest — biaya dasar

Ambang terpilih: 0,80 (5 menit), 0,55 (60 menit), 0,55 (1.440 menit).
Buy-and-hold test 2022–2026: −0,0478.

| Horizon | Ambang | Transaksi | Long/Short | Menang | Win rate | Gross sum | Net sum | Rata-rata net |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 5 menit | 0,80 | 96 | 74/22 | 24 | 25,0% | +0,047444 | **−0,451756** | −0,47% |
| 60 menit | 0,55 | 150 | 104/46 | 57 | 38,0% | +0,169637 | **−0,610363** | −0,41% |
| 1.440 menit | 0,55 | 37 | 37/0 | 15 | 40,5% | −0,147593 | **−0,339993** | −0,92% |

Dengan biaya dasar, ketiga horizon rugi. Bahkan tanpa biaya dan tanpa
latency, horizon 1.440 menit tetap rugi (−0,0476). Horizon 5 dan 60 menit
hanya positif saat biaya nol dan latency nol (+0,1176 dan +0,2292), lalu
langsung negatif setelah fee 20 bps saja (−0,2784 dan −0,3708). Ini hasil
negatif yang terukur, bukan alasan untuk melonggarkan ambang.

## Sensitivitas biaya dan latency

| Horizon | Skenario | Fee/sisi | Spread/sisi | Slippage/sisi | Latency | Transaksi | Net sum | Rata-rata (bps) | Win rate |
|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|
| 5 | tanpa biaya, latency 0 | 0 | 0 | 0 | 0 | 99 | +0,1176 | +11,88 | 52,5% |
| 5 | tanpa biaya, latency 1 | 0 | 0 | 0 | 1 | 96 | +0,0474 | +4,94 | 49,0% |
| 5 | fee 20 bps, latency 0 | 20 | 0 | 0 | 0 | 99 | −0,2784 | −28,12 | 40,4% |
| 5 | **dasar** | 20 | 1 | 5 | 1 | 96 | −0,4518 | −47,06 | 25,0% |
| 5 | taker Bitstamp 30 bps | 30 | 1 | 5 | 1 | 96 | −0,6438 | −67,06 | 18,8% |
| 5 | taker Bitstamp 40 bps | 40 | 1 | 5 | 1 | 96 | −0,8358 | −87,06 | 14,6% |
| 5 | biaya dasar ×2 | 40 | 2 | 10 | 1 | 96 | −0,9510 | −99,06 | 12,5% |
| 60 | tanpa biaya, latency 0 | 0 | 0 | 0 | 0 | 150 | +0,2292 | +15,28 | 55,3% |
| 60 | tanpa biaya, latency 1 | 0 | 0 | 0 | 1 | 150 | +0,1696 | +11,31 | 52,7% |
| 60 | fee 20 bps, latency 0 | 20 | 0 | 0 | 0 | 150 | −0,3708 | −24,72 | 46,7% |
| 60 | **dasar** | 20 | 1 | 5 | 1 | 150 | −0,6104 | −40,69 | 38,0% |
| 60 | taker Bitstamp 30 bps | 30 | 1 | 5 | 1 | 150 | −0,9104 | −60,69 | 34,0% |
| 60 | taker Bitstamp 40 bps | 40 | 1 | 5 | 1 | 150 | −1,2104 | −80,69 | 30,0% |
| 60 | biaya dasar ×2 | 40 | 2 | 10 | 1 | 150 | −1,3904 | −92,69 | 26,0% |
| 1.440 | tanpa biaya, latency 0 | 0 | 0 | 0 | 0 | 37 | −0,0476 | −12,87 | 51,4% |
| 1.440 | tanpa biaya, latency 1 | 0 | 0 | 0 | 1 | 37 | −0,1476 | −39,89 | 48,6% |
| 1.440 | fee 20 bps, latency 0 | 20 | 0 | 0 | 0 | 37 | −0,1956 | −52,87 | 48,6% |
| 1.440 | **dasar** | 20 | 1 | 5 | 1 | 37 | −0,3400 | −91,89 | 40,5% |
| 1.440 | taker Bitstamp 30 bps | 30 | 1 | 5 | 1 | 37 | −0,4140 | −111,89 | 37,8% |
| 1.440 | taker Bitstamp 40 bps | 40 | 1 | 5 | 1 | 37 | −0,4880 | −131,89 | 29,7% |
| 1.440 | biaya dasar ×2 | 40 | 2 | 10 | 1 | 37 | −0,5324 | −143,89 | 29,7% |

## Per rezim (tahun kalender) dan kegagalan

### Horizon 5 menit

| Tahun | Sampel | Brier | NLL | ECE | Akurasi | Akurasi prior | `flat` | Transaksi | Net sum | Bendera |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|
| 2022 | 511.496 | 0,6330 | 1,0510 | 0,0637 | 0,4577 | 0,4359 | 43,6% | 42 | −0,2734 | backtest rugi |
| 2023 | 504.741 | 0,5826 | 0,9803 | **0,1646** | 0,6018 | 0,5965 | 59,6% | 12 | −0,0051 | ECE ≥ 0,15; backtest rugi |
| 2024 | 509.166 | 0,6333 | 1,0515 | 0,0590 | 0,4628 | 0,4517 | 45,2% | 21 | −0,1255 | backtest rugi |
| 2025 | 519.635 | 0,6038 | 1,0101 | 0,1204 | 0,5448 | 0,5380 | 53,8% | 10 | −0,0280 | backtest rugi |
| 2026 | 485.440 | 0,5978 | 1,0017 | 0,1318 | 0,5604 | 0,5530 | 55,3% | 11 | −0,0198 | backtest rugi |

### Horizon 60 menit (horizon gerbang)

| Tahun | Sampel | Brier | NLL | ECE | Akurasi | Akurasi prior | `flat` | Transaksi | Net sum | Bendera |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|
| 2022 | 510.424 | 0,6272 | 1,0429 | 0,0732 | 0,4655 | 0,4507 | 45,1% | 68 | −0,2456 | backtest rugi |
| 2023 | 503.594 | 0,5651 | 0,9563 | **0,1640** | 0,6253 | 0,6230 | 62,3% | 24 | −0,0793 | ECE ≥ 0,15; backtest rugi |
| 2024 | 506.204 | 0,6238 | 1,0381 | 0,0637 | 0,4833 | 0,4764 | 47,6% | 22 | −0,1397 | backtest rugi |
| 2025 | 519.235 | 0,5917 | 0,9934 | 0,1116 | 0,5596 | 0,5559 | 55,6% | 20 | −0,0971 | backtest rugi |
| 2026 | 485.220 | 0,5903 | 0,9914 | 0,1118 | 0,5611 | 0,5564 | 55,6% | 16 | −0,0487 | backtest rugi |

### Horizon 1.440 menit

| Tahun | Sampel | Brier | NLL | ECE | Akurasi | Akurasi prior | `flat` | Transaksi | Net sum | Bendera |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|
| 2022 | 486.122 | 0,6218 | 1,0339 | 0,1227 | 0,5305 | 0,5319 | 53,2% | 18 | −0,3722 | akurasi < prior; backtest rugi |
| 2023 | 480.781 | 0,5741 | 0,9667 | **0,2611** | 0,6893 | 0,6950 | 69,5% | 4 | −0,0696 | ECE ≥ 0,15; akurasi < prior; backtest rugi |
| 2024 | 469.560 | 0,6148 | 1,0244 | **0,1535** | 0,5691 | 0,5728 | 57,3% | 7 | +0,2130 | ECE ≥ 0,15; akurasi < prior |
| 2025 | 512.275 | 0,5801 | 0,9747 | **0,2413** | 0,6663 | 0,6704 | 67,0% | 3 | −0,0018 | ECE ≥ 0,15; akurasi < prior; backtest rugi |
| 2026 | 479.700 | 0,5844 | 0,9804 | **0,2148** | 0,6398 | 0,6426 | 64,3% | 5 | −0,1094 | ECE ≥ 0,15; akurasi < prior; backtest rugi |

## Drift dan kegagalan yang tercatat

- **Distribusi kelas bergeser.** Porsi `flat` di test 60 menit naik dari
  45,1% (2022) ke 62,3% (2023), lalu 47,6% / 55,6% / 55,6%, sedangkan
  train 34,0%. Ambang tetap dari train, jadi kelas `flat` jauh lebih
  sering muncul di test.
- **ECE gagal di beberapa rezim.** ECE ≥ 0,15 muncul di 2023 untuk horizon
  5 dan 60 menit, dan di 2023–2026 untuk horizon 1.440 menit (puncak
  0,2611 pada 2023). Kalibrasi belum selesai.
- **Akurasi 1.440 menit di bawah prior di semua tahun** walaupun Brier dan
  NLL lebih rendah; prior selalu menjawab `flat` dan kelas itu mayoritas.
- **Backtest biaya dasar rugi di semua tahun kecuali 1.440 menit 2024**
  (+0,2130 dari 7 transaksi). Angka 7 transaksi itu terlalu kecil untuk
  klaim; secara keseluruhan horizon 1.440 menit tetap rugi −0,3400.
- **Latency saja sudah membalik hasil tanpa biaya.** Pada 5 menit, net sum
  turun dari +0,1176 ke +0,0474 saat masuk digeser satu bar; pada 1.440
  menit dari −0,0476 ke −0,1476. Ini menunjukkan eksekusi di close yang
  sama tidak realistis untuk horizon pendek.

## Yang belum diukur

- Temperature scaling, conformal coverage, average set size, abstain, dan
  risk gate belum ada di Fase 5.
- Pembanding Kronos/Kev belum di-backtest dengan biaya; jalur skor mereka
  (`phase5_scores`) masih tanpa biaya dan cakupannya kecil.
- Satu ambang per horizon, satu asumsi spread (1 bps per sisi), dan tidak
  ada funding/borrow cost. Spread 1 bps adalah asumsi, bukan data order
  book.
- Belum ada uji beberapa seed atau selang kepercayaan untuk backtest.

## Batas penggunaan

- **Bisa:** mengutip angka biaya, latency, dan hasil per rezim beserta
  asumsinya; laporan ini menunjukkan baseline tidak menghasilkan laba
  bersih pada biaya dasar di ketiga horizon.
- **Belum bisa:** mengklaim Gate 5 lulus, mengklaim strategi profitable,
  atau memakai angka ini sebagai sinyal trading.
- **Jangan dipakai untuk:** mengeksekusi transaksi atau mengubah jalur
  keputusan Fase 6. Backtest ini murni offline.

## Cara replay

```bash
./scripts/phase5-backtest.sh
```

Skrip menulis ulang `runs/030-phase5-backtest/metrics.json`. Nilai
metrik dan backtest diharapkan sama karena seed tetap dan tidak ada RNG
atau jam di jalur perhitungan; waktu kompilasi tidak masuk ke JSON.
