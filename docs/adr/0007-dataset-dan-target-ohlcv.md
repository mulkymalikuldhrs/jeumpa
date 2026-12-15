# ADR-0007 — Dataset OHLCV dan definisi target Fase 5

- Status: diterima; data sudah diunduh dan dipin (versi 802, 2026-12-06),
  split kronologis dan uji anti-lookahead sudah dijalankan
  (`runs/015-phase5-split/`), baseline dan pembanding sudah diukur, dan
  backtest biaya/per rezim ada di `runs/030-phase5-backtest/`; Gate 5 tetap
  `[ ]` karena coverage, abstain, temperature scaling, dan risk gate belum ada
- Tanggal: 2026-12-04
- Prinsip: #1, #5, #6, #7, #9
- Terkait: ADR-0005 (bukti di `runs/`), ADR-0006 (Kronos hanya pembanding,
  tahap D)

## Konteks

Fase 5 membutuhkan data OHLCV berlisensi jelas sebelum Kronos boleh
dipakai sebagai pembanding. Tanpa itu, perbandingan hanya menghasilkan
angka yang tidak dapat dipublikasikan atau direproduksi. Repo ini
Apache-2.0 dan offline-first, sehingga lisensi data harus mengizinkan
penelitian dan tidak memaksa lisensi non-komersial pada proyek.

Kandidat yang diperiksa pada 2026-12-04:

| Sumber | Lisensi | Catatan |
|---|---|---|
| Kaggle "Bitcoin Historical Data" (Zielak/mczielinski), Bitstamp BTC/USD 1 menit | CC BY-SA 4.0 | ~397 MB, 2012 sampai sekarang, atribusi wajib, ShareAlike pada adaptasi data |
| Binance Vision (`data.binance.vision`) | CC BY-NC-SA 4.0 + Vision Dataset Terms | non-komersial; hosting/redistribusi dilarang tanpa lisensi enterprise |
| Kaggle "OHLCV Cryptocurrencies from Binance" | CC0 (diklaim pengunggah) | ditolak: pengunggah tidak dapat memberikan CC0 atas data yang oleh Binance dibatasi NC |
| Zenodo/Hugging Face varian | campuran CC BY-NC, MIT atas data pihak lain | ditolak karena alasan yang sama atau provenance tidak jelas |

## Keputusan

### 1. Dataset

**Bitstamp BTC/USD 1 menit lewat Kaggle "Bitcoin Historical Data"
(Zielak/mczielinski), CC BY-SA 4.0.** Atribusi yang wajib disertakan:
"Zielak (mczielinski), Bitcoin Historical Data, Kaggle".

- Data **tidak** disimpan di git: ukurannya besar dan ShareAlike akan
  membebani repo Apache-2.0. Yang dicatat adalah URL, versi, SHA256, dan
  lisensi di `configs/datasets.yaml`.
- Berkas turunan yang dipublikasikan (misalnya bar hasil resampling)
  adalah adaptasi data dan harus tetap CC BY-SA 4.0 dengan atribusi yang
  sama. Tabel metrik dan model bukan salinan data.
- Unduhan memakai Kaggle API dan versi dataset dipin; hash diisi setelah
  unduhan pertama, bukan dikarang.

### 2. Bar dan pembersihan

- Bar dasar 1 menit; horizon dihitung pada bar 1 menit tanpa resampling
  untuk target utama, sehingga tidak ada ambiguitas batas bar.
- Bar dengan volume 0 dan OHLC identik dibuang sebagai menit yang tidak
  diperdagangkan atau hasil pengisian. Aturan ini dicatat di config dan
  dilaporkan berapa baris yang dibuang.
- Bar yang hilang tidak diinterpolasi untuk target; horizon yang
  melewati celah > 5 menit dibuang.

### 3. Target

Target adalah **return log** dari close:

```
r(t, H) = ln( close(t + H) / close(t) )
```

Prediksi dibuat pada penutupan bar `t` dan hanya boleh memakai data
sampai `t` (termasuk close `t`). `close(t + H)` adalah label, tidak
pernah menjadi fitur.

Distribusi kelas dibentuk dari kuantil **train split saja**:

- `q33` dan `q67` dari `r(t, H)` pada train;
- kelas `down` bila `r < q33`, `flat` bila `q33 ≤ r ≤ q67`, `up` bila
  `r > q67`.

Ambang kuantil disimpan di config dan di `metrics.json`. Karena kelas
`flat` didefinisikan oleh kuantil, komposisi kelas train hampir seimbang
menurut konstruksi, tetapi bisa bergeser di test; pergeseran itu
dilaporkan.

Distribusi probabilitas adalah keluaran utama (Brier, NLL, ECE,
conformal), bukan hanya arah. Return mentah tetap dilaporkan untuk
backtest.

### 4. Horizon

| Peran | Horizon `H` | Alasan |
|---|---|---|
| Utama (gerbang) | 60 menit | cukup lama agar biaya tidak mendominasi, cukup pendek agar sampel banyak |
| Sekunder | 5 menit | menguji apakah sinyal bertahan pada noise mikro |
| Sekunder | 1 hari (1.440 menit) | pembanding skala harian dan rezim |

Gate 5 dinilai pada `H = 60` menit. Horizon lain dilaporkan dan tidak
boleh dipakai untuk memilih hasil terbaik setelah melihat test.

### 5. Split kronologis dan anti-lookahead

Split berurutan, tanpa pengacakan:

| Split | Rentang | Kegunaan |
|---|---|---|
| train | 2012-01-01 – 2018-12-31 | fitting bobot, kuantil target, normalisasi |
| validation | 2019 | pemilihan model dan hyperparameter |
| probability-calibration | 2020 | temperature scaling |
| conformal-calibration | 2021 | ambang conformal |
| test | 2022-01-01 – akhir porsi CC BY-SA | evaluasi akhir, tidak untuk tuning |

- **Purge/embargo** satu hari penuh di antara split, lebih besar dari
  horizon terpanjang, sehingga label train tidak menyentuh fitur split
  berikutnya.
- Normalisasi fitur memakai statistik train saja.
- Fitur hanya dari bar `≤ t`; tes anti-lookahead wajib memastikan
  menggeser satu bar fitur tidak mengubah label.
- Test mencakup 2022 (bear), 2023–2024 (pemulihan), jadi hasil dilaporkan
  per rezim, bukan hanya agregat.

### 6. Baseline dan pembanding

Sebelum Kronos dipakai, baseline harus ada pada horizon yang sama:
prior kelas train, regresi logistik pada fitur lag/volatilitas, dan MLP
kecil sebagai pembanding — mengikuti pola Gate 1.

Kronos hanya pembanding eksternal di `train/`:

- varian terkecil yang tersedia; nama, versi, hash, lisensi, dan jumlah
  parameter dicatat;
- bobot tidak disimpan di repo, tidak menjadi dependensi crate Rust, dan
  tidak masuk jalur keputusan;
- batas 40M berlaku untuk konfigurasi inference Jeumpa. Bila Kronos
  melewati batas itu, ia tetap boleh menjadi pembanding di `train/`
  tetapi tidak boleh dipromosikan ke jalur keputusan.

### 7. Biaya dan evaluasi ekonomi

Backtest memakai asumsi eksplisit yang dicatat di config:

- biaya 0,20% per sisi (0,40% pulang-pergi) dan slippage 5 bps;
- angka ini **asumsi** dan harus diverifikasi terhadap jadwal biaya
  Bitstamp sebelum angka backtest dilaporkan;
- posisi hanya dibuka bila probabilitas kelas terarah melewati ambang
  yang ditetapkan pada validation;
- spread, fee, slippage, dan latency masuk ke laporan; tidak ada
  eksekusi otomatis dan tidak ada uang nyata.

## Konsekuensi

Baik: dataset punya lisensi tertulis dan atribusi jelas; target, horizon,
split, dan biaya ditetapkan sebelum hasil; Kronos tidak bisa menjadi
"model utama" tanpa melewati pembanding yang sama.

Buruk: ShareAlike membatasi publikasi ulang data; data 397 MB harus
diunduh di luar git; Bitstamp adalah satu bursa, jadi hasil tidak
mewakili pasar global; 2012–2015 adalah periode likuiditas rendah yang
bisa mendominasi train.

Yang harus diselaraskan: `configs/datasets.yaml`, `docs/criteria.md`
(Gate 5), `TODO.md` Fase 5, dan `USABLE.md` saat Fase 5 punya kode.

## Cara memverifikasi

1. `configs/datasets.yaml` memuat URL, versi, SHA256, lisensi, dan
   atribusi untuk dataset ini; hash cocok dengan berkas yang dipakai.
2. Split manifest dan ambang kuantil tersimpan di
   `runs/<session>/metrics.json`; tidak ada final-test tuning.
3. Tes anti-lookahead hijau dan digambarkan cara kerjanya.
4. Brier, NLL, ECE, coverage, set size, dan abstain dilaporkan per
   horizon dan per rezim.
5. Backtest menyertakan fee, slippage, dan latency dengan asumsi
   tertulis.
6. Kronos dibandingkan pada fixture dan split yang sama, dengan versi,
   lisensi, dan jumlah parameter dicatat.

Selama butir 1–6 belum ada, Gate 5 tetap `[ ]` dan tidak ada klaim
performa pasar.

## Revisi (2026-12-08) — target, horizon, dan split yang dijalankan

Bagian ini mencatat apa yang benar-benar dieksekusi, tanpa mengubah
keputusan di atas. Bukti: `runs/015-phase5-split/summary.json` dan
`REPORT.md`; kode: `crates/jeumpa-market/src/lib.rs` dan
`crates/jeumpa-market/examples/phase5_split.rs`; perintah
`./scripts/phase5-split.sh`.

**Target.** `r(t, H) = ln(close(t + H) / close(t))`, unit return log tanpa
dimensi, `H` dalam bar 1 menit. Prediksi dibuat pada penutupan bar `t`;
fitur hanya membaca bar dengan indeks ≤ `t`; `close(t + H)` adalah label
dan tidak pernah menjadi fitur. Kelas `down`/`flat`/`up` memakai `q33` dan
`q67` dari label train saja.

**Horizon.** 5, 60, dan 1.440 menit, dengan `H = 60` sebagai horizon
gerbang. Ketiganya dihitung pada bar 1 menit tanpa resampling.

**Split.** Batas tahun pada §5 dipertahankan apa adanya, dihitung dari
timestamp bar yang sudah dibersihkan:

| Peran | Tahun | Baris |
|---|---|---:|
| train | 2012–2018 | 2.458.489 |
| validation | 2019 | 508.339 |
| probability-calibration | 2020 | 518.894 |
| conformal-calibration | 2021 | 521.938 |
| test | 2022 – 2026-12-06 | 2.532.524 |

**Embargo.** Satu hari penuh (1.440 bar) dipotong dari ujung setiap peran,
bukan dari awal peran berikutnya; efeknya sama karena peran bersambung,
dan ini membuat indeks label tertinggi tetap di dalam peran asalnya.
Horizon yang melewati celah antar-bar lebih dari 5 menit dibuang, tidak
diinterpolasi.

**Uji anti-lookahead yang dijalankan.** Timestamp naik ketat; peran
bersambung dan tidak tumpang tindih; indeks label di dalam peran; fitur
pada `t` identik bila dihitung pada deret penuh dan pada potongan yang
berakhir di `t` (65 sampel); fitur tidak berubah ketika seluruh close
setelah `t` dikali 3 (3 sampel); label berubah ketika `close(t + H)`
diubah, sehingga label memang membaca horizon. Semua lulus pada dataset
yang dipin, dan 12 tes unit menegakkan aturan yang sama pada deret kecil.

**Yang masih terbuka.** Normalisasi train-only belum diuji, baseline per
horizon belum ada, biaya spread/fee/slippage belum masuk, laporan per
rezim belum dibuat, dan Kronos belum dijalankan. Karena itu Gate 5 tetap
`[ ]` dan tidak ada klaim performa pasar di revisi ini.

## Revisi (2026-12-15) — backtest biaya, per rezim, dan drift

Bagian ini menjalankan §7 pada baseline logistic tanpa mengubah keputusan
di atas. Bukti: `runs/030-phase5-backtest/metrics.json` dan `REPORT.md`;
kode: `crates/jeumpa-market/examples/phase5_backtest.rs` dan
`crates/jeumpa-market/src/backtest.rs`; asumsi:
`configs/phase5-backtest.yaml`; perintah: `./scripts/phase5-backtest.sh`.
Jalur keputusan Fase 6 tidak diubah.

- **Biaya dasar.** Fee 20 bps + spread 1 bps + slippage 5 bps per sisi
  (26 bps per sisi, 52 bps pulang-pergi) dan latency 1 bar. Jadwal resmi
  Bitstamp dibaca 2026-12-15: taker pair standar 0,40% di bawah $10.000,
  0,30% di atas $10.000, dan 0,20% di atas $100.000 volume 30 hari. Jadi
  fee 0,20% mewakili tier > $100.000; sensitivitas 30 dan 40 bps ikut
  dilaporkan.
- **Ambang.** Kisi 0,50–0,90 dipilih di validation dengan syarat minimal
  100 transaksi. Terpilih 0,80 / 0,55 / 0,55 untuk 5 / 60 / 1.440 menit;
  test tidak dipakai untuk memilih ambang.
- **Hasil biaya dasar.** Net sum −0,4518 (5 menit, 96 transaksi), −0,6104
  (60 menit, 150 transaksi), −0,3400 (1.440 menit, 37 transaksi); tanpa
  biaya dan tanpa latency hanya 5 dan 60 menit yang positif tipis. Hasil
  negatif ini dicatat apa adanya.
- **Per rezim dan drift.** Brier/NLL/ECE/akurasi dilaporkan per tahun test
  2022–2026. Porsi kelas `flat` bergeser dari 45,1% (2022) ke 62,3% (2023)
  di 60 menit (train 34,0%); ECE ≥ 0,15 muncul di 2023 (5/60 menit) dan
  2023–2026 (1.440 menit); akurasi 1.440 menit di bawah prior di semua
  tahun.

**Yang masih terbuka.** Coverage, prediction-set size, abstain, temperature
scaling, MLP, backtest pembanding berbiaya, dan risk gate belum ada. Gate 5
tetap `[ ]`.
