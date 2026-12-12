# USABLE — jeumpa-market

Status: **fondasi Fase 5 siap dipakai** — parser bar, split kronologis lima
peran, purge horizon, aturan celah, dan fitur yang hanya membaca bar sampai
`t` sudah diukur pada data nyata. Bukti: `runs/015-phase5-split/`
(`summary.json` dan `REPORT.md`, 2026-12-08). Gate 5 tetap `[ ]` karena
belum ada model, baseline, biaya dagang, atau pembanding Kronos.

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

Enam uji anti-lookahead di `summary.json` semuanya lulus:
`timestamps_strictly_increasing`, `splits_contiguous_and_disjoint`,
`label_index_inside_own_split`, `features_prefix_invariant` (65 indeks),
`features_ignore_future_bars` (3 indeks), dan
`label_reads_close_at_horizon` (indeks 1000).

## Tes

`cargo test -p jeumpa-market` menjalankan tes unit di `src/lib.rs`. Yang
dikunci:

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
- format UTC cocok pada tiga waktu yang diketahui.

## Belum bisa

- **Model di luar baseline.** Baseline prior dan softmax regression sudah
  diukur; belum ada MLP, temperature scaling, conformal, abstain, atau
  pembanding Kronos.
- **Biaya dagang.** Tidak ada spread, fee, slippage, atau backtester.
- **Pembanding Kronos.** Belum ada.
- **Split selain ADR-0007 §5.** Tahun mulai tetap dan hard-coded; skema lain
  tidak diukur.
- **Aturan celah.** Ambang 5 menit adalah pilihan ADR, bukan hasil
  pengukuran. Horizon 1440 menit kehilangan 1,50 juta baris train karena
  aturan ini, jadi perbandingan antar-horizon memakai jumlah baris berbeda.
- **Klaim umum.** Satu bursa, satu pasangan, satu berkas.

## Jangan dipakai untuk

- Mengklaim akurasi atau keuntungan: run ini hanya membuktikan split dan
  aturan anti-lookahead, bukan kualitas prediksi.
- Menyimpulkan hasil backtest: belum ada backtester.
- Menganggap kelas seimbang: split kronologis membuat komposisi kelas
  bergeser menurut waktu. Pada horizon 60 menit, kelas `flat` di test
  1.343.592 baris, jauh lebih besar dari 674.472 di train.
- Menyesuaikan ambang pada test: q33/q67 harus tetap dari train.
