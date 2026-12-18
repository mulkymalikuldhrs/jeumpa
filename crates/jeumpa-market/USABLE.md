# USABLE — jeumpa-market

Status: **fondasi dan baseline Fase 5 siap dipakai** — parser bar, split
kronologis lima peran, purge horizon, aturan celah, fitur yang hanya
membaca bar sampai `t`, baseline logistic, dan backtest berbiaya sudah
diukur pada data nyata. Bukti: `runs/015-phase5-split/`,
`runs/019-phase5-baseline/`, dan `runs/030-phase5-backtest/`. Gate 5 tetap
`[ ]` karena temperature scaling, conformal, abstain, coverage, dan set size
time-series belum diukur; risk gate ada sebagai pustaka murni (`risk`) dan
belum dihubungkan ke eksekusi. Pembanding Kronos/Kev sudah diukur di
`runs/020-kronos-comparison/`, `runs/026-kronos-1440/`, dan
`runs/027-kev-1440/`.

Snapshot ini **tidak** membaca masa depan di jalur fitur. Label boleh
membaca `close(t + H)`, tetapi indeks labelnya tetap di dalam peran asalnya
lewat embargo satu hari.

## Bisa

- **Parse** satu baris CSV `Timestamp,Open,High,Low,Close,Volume` menjadi
  `Bar` dengan timestamp detik UTC (`parse_bar_line`). Baris pendek, angka
  bukan bilangan, dan nilai tak hingga ditolak dengan pesan yang menyebut
  medannya; timestamp negatif juga ditolak.
- **Bersihkan** bar pengisian: bar dengan `Volume == 0` dan OHLC identik
  dibuang (`is_tradable`), tanpa interpolasi.
- **Bagi** deret menjadi lima peran menurut batas tahun kalender ADR-0007
  §5: train 2012–2018, validation 2019, probability-calibration 2020,
  conformal-calibration 2021, test 2022 sampai akhir data
  (`calendar_splits`). Peran yang kosong menghasilkan `None`, bukan split
  yang bergeser diam-diam.
- **Purge** ujung setiap peran sepanjang horizon supaya label terpanjang
  tidak keluar peran (`purge`, `PURGE_BARS = 1_440`).
- **Tolak horizon yang melewati celah** lebih dari 5 menit (`MAX_GAP_SECONDS
  = 300`) lewat tabel `next_big_gap` dan `window_without_big_gap`, O(1) per
  baris.
- **Hitung label** `ln(close(t + H) / close(t))` (`log_return_label`) dan
  **fitur** empat angka: lag return log 1, 5, 15 menit dan volatilitas
  return 15 menit (`log_return_features`).
- **Hitung ambang kelas** q33/q67 dengan interpolasi linear dari label yang
  diberikan pemanggil (`class_thresholds`, `classify`). Hanya train yang
  boleh diberikan; fungsinya hanya melihat potongan yang diterimanya.
- **Periksa urutan waktu** (`first_non_increasing`) dan **format waktu**
  (`utc_string`, `utc_year`) tanpa dependensi; crate ini memakai `f64` dan
  std saja.
- **Hitung biaya dan return backtest** (`backtest::CostModel`,
  `directional_signal`, `net_trade_return`, `TradeStats`): fee, spread, dan
  slippage per sisi, arah long/short, return bersih pulang-pergi, dan
  akumulasi transaksi pada stake tetap. Contoh `phase5_backtest` memilih
  ambang di validation dan menjalankan simulasi non-tumpang-tindih.
- **Periksa risk gate** (`risk::RiskLimits`, `risk::RiskState`,
  `risk::check_stake`): menolak stake non-finite atau non-positif, stake di
  atas `max_stake`, eksposur terbuka ditambah stake di atas
  `max_total_exposure`, dan rugi harian yang mencapai `max_daily_loss`.
  Modul ini murni tanpa I/O dan tidak pernah mengirim order; belum
  dihubungkan ke backtest.

## Angka yang terukur — `runs/015-phase5-split`

Perintah: `./scripts/phase5-split.sh` (default `OUT=runs/015-phase5-split`),
build `--release`, sekitar 5 detik untuk 7,85 juta baris.

Dataset Bitstamp BTC/USD 1 menit, CC BY-SA 4.0 (atribusi di `summary.json`),
SHA256 `1ad97b18…fef4a`, sama dengan `configs/datasets.yaml`.

| Properti | Nilai |
|---|---:|
| Baris data (tanpa header) | 7.852.603 |
| Dibuang (volume 0, OHLC identik) | 1.312.419 |
| Dipertahankan | 6.540.184 |
| Baris invalid | 0 |
| Rentang setelah pembersihan | 2012-01-01 04:16 – 2026-12-06 04:43 UTC |

Batas split yang tercatat:

| Peran | Baris | Mulai | Selesai |
|---|---:|---|---|
| train | 2.458.489 | 2012-01-01 04:16 | 2018-12-31 23:59 |
| validation | 508.339 | 2019-01-01 00:00 | 2019-12-31 23:59 |
| probability_calibration | 518.894 | 2020-01-01 00:00 | 2020-12-31 23:59 |
| conformal_calibration | 521.938 | 2021-01-01 00:00 | 2021-12-31 23:59 |
| test | 2.532.524 | 2022-01-01 00:00 | 2026-12-06 04:43 |

Baris berlabel per horizon, setelah embargo dan aturan celah:

| Horizon | Baris berlabel | Dibuang embargo | Dibuang celah >5 mnt | q33 | q67 |
|---:|---:|---:|---:|---:|---:|
| 5 menit | 6.417.611 | 7.200 | 115.373 | −0,000586 | +0,000697 |
| 60 menit | 6.051.542 | 7.200 | 481.442 | −0,002018 | +0,002576 |
| 1440 menit | 4.887.557 | 7.200 | 1.645.427 | −0,013791 | +0,022847 |

Baseline sudah diukur di `runs/019-phase5-baseline/` (2026-12-12): prior
kelas train dan softmax regression 15 parameter, dilatih per horizon dengan
normalisasi train-only, dievaluasi pada semua baris berlabel. Pada split
test, logistic memberi Brier 0,6103/0,5997/0,5948 dan NLL
1,0191/1,0046/0,9957 untuk 5/60/1440 menit; prior memberi 0,6631/0,6628/
0,6609 dan 1,0933/1,0928/1,0901. ECE test logistic masih 0,098–0,199, jadi
kalibrasi belum selesai.

Backtest biaya dan laporan per rezim ada di `runs/030-phase5-backtest/`
(2026-12-15, `./scripts/phase5-backtest.sh`): fee 20 bps + spread 1 bps +
slippage 5 bps per sisi, latency 1 bar, ambang dipilih di validation
(0,80 / 0,55 / 0,55), transaksi non-tumpang-tindih dengan stake tetap 1.
Net sum biaya dasar: −0,4518 (5 menit, 96 transaksi), −0,6104 (60 menit,
150 transaksi), −0,3400 (1.440 menit, 37 transaksi); buy-and-hold test
−0,0478. Tanpa biaya dan tanpa latency, 5 dan 60 menit positif tipis
(+0,1176 dan +0,2292), 1.440 menit tetap negatif (−0,0476). ECE ≥ 0,15
muncul di 2023 (5/60 menit) dan 2023–2026 (1.440 menit); akurasi 1.440
menit di bawah prior di semua tahun. Sensitivitas fee 0/20/30/40 bps dan
latency 0/1 ada di `metrics.json`.

Enam uji anti-lookahead di `summary.json` semuanya lulus:
`timestamps_strictly_increasing`, `splits_contiguous_and_disjoint`,
`label_index_inside_own_split`, `features_prefix_invariant` (65 indeks),
`features_ignore_future_bars` (3 indeks), dan
`label_reads_close_at_horizon` (indeks 1000).

## Tes

`cargo test -p jeumpa-market` menjalankan 22 tes unit (12 di `src/lib.rs`,
4 di `src/backtest.rs`, 6 di `src/risk.rs`). Yang dikunci:

- baris pendek, bukan angka, dan tak hingga ditolak; baris sah terbaca;
- hanya bar volume 0 dengan OHLC identik yang dibuang;
- split mengikuti batas tahun ADR, bersambung, dan totalnya sama dengan
  jumlah baris; data yang tidak mencakup tiap peran ditolak;
- purge menjaga indeks label tertinggi tetap di dalam perannya;
- label membaca bar tepat `H` langkah ke depan dan `None` bila bar itu
  tidak ada;
- fitur pada `t` sama dihitung pada deret penuh dan pada potongan yang
  berakhir di `t`;
- fitur tidak berubah ketika semua bar setelah `t` dikali;
- ambang kelas hanya memakai baris yang diberikan, dan menambah baris
  ekstrem menggeser ambang (alasan test rows tidak pernah diberikan);
- jendela `[t, t + H]` ditolak bila melewati celah 10 menit;
- timestamp yang tidak naik ketat dilaporkan beserta indeksnya;
- format UTC cocok pada tiga waktu yang diketahui;
- biaya per sisi dan pulang-pergi dijumlah dengan benar, komponen negatif
  atau non-finite ditolak;
- sinyal butuh ambang dan pemimpin kelas yang ketat; return long/short
  mengikuti arah dan dikurangi biaya pulang-pergi; statistik transaksi
  menghitung menang, long/short, dan exposure.

## Belum bisa

- **Model di luar baseline.** Baseline prior dan softmax regression sudah
  diukur; belum ada MLP, temperature scaling, conformal, atau abstain.
- **Backtest terbatas.** `runs/030-phase5-backtest/` sudah memasukkan fee,
  spread, slippage, dan latency, tetapi hanya untuk baseline logistic, satu
  ambang per horizon, stake tetap, tanpa funding/borrow, dan belum
  dihubungkan ke risk gate.
- **Pembanding berbiaya.** Kronos dan Kev sudah diukur sebagai pembanding
  probabilitas, tetapi belum di-backtest dengan biaya; jalur skor
  `phase5_scores` masih tanpa biaya.
- **Split selain ADR-0007 §5.** Tahun mulai tetap dan hard-coded; skema lain
  tidak diukur.
- **Aturan celah.** Ambang 5 menit adalah pilihan ADR, bukan hasil
  pengukuran. Horizon 1440 menit kehilangan 1,50 juta baris train karena
  aturan ini, jadi perbandingan antar-horizon memakai jumlah baris berbeda.
- **Klaim umum.** Satu bursa, satu pasangan, satu berkas.

## Jangan dipakai untuk

- Mengklaim akurasi atau keuntungan: run ini hanya membuktikan split dan
  aturan anti-lookahead, bukan kualitas prediksi.
- Menyimpulkan profitabilitas: backtest hanya satu model, satu ambang,
  satu asumsi biaya, dan tanpa risk gate; biaya dasar rugi di ketiga
  horizon (`runs/030-phase5-backtest/`).
- Menganggap kelas seimbang: split kronologis membuat komposisi kelas
  bergeser menurut waktu. Pada horizon 60 menit, kelas `flat` di test
  1.343.592 baris, jauh lebih besar dari 674.472 di train.
- Menyesuaikan ambang pada test: q33/q67 harus tetap dari train.
