# TODO — Probability-first

Sumber checklist implementasi. README merangkum fase; jika ada perbedaan,
file ini menjadi daftar tugas rinci. Semua status harus mencerminkan
berkas dan bukti yang benar-benar ada.

## Prasyarat operasional
- [ ] Konfirmasi spesifikasi laptop: CPU, RAM, OS.
- [ ] Siapkan repo Hugging Face privat `jeumpa` untuk checkpoint (jika training GPU diperlukan).
- [ ] Verifikasi kuota dan akses Kaggle.
- [ ] Buat manifest eksperimen dan pin dataset sebelum training.

## Fase 0 · Fondasi numerik — PASSED
- [x] Tensor dan operasi numerik dasar.
- [x] Linear/MLP dan training XOR.
- [x] Baseline tercatat di `runs/000-baseline/metrics.json`.
- [x] `crates/jeumpa-core/USABLE.md`.
- [x] Gate 0 lulus.

Bukti XOR: 17 parameter, 2.000 epoch, loss akhir 0 pada `f32`, max
absolute error 0, 4/4 benar. Nol itu artefak tugas empat titik karena
tanh menjenuh, bukan klaim akurasi. Ini hanya membuktikan baseline XOR,
bukan kualitas probabilitas atau performa umum.

## Komponen yang disebut dokumentasi lama
- [ ] Implementasi attention di `jeumpa-core`: **tidak ada** di snapshot
  GitHub ini. Dokumentasi lama menyebutnya tersedia; itu keliru.
- [ ] Modul offline Bahasa Aceh (`jeumpa-aceh`): **tidak ada** di snapshot
  ini, termasuk crate-nya.
- [x] Cermin GitLab dan Codeberg dibaca ulang pada 2026-12-10: `main` di
  GitHub, Codeberg, dan GitLab sama, semua push berupa fast-forward, dan
  token GitLab yang tersedia diterima saat `ls-remote` dan `push`.
  Rincian dan cara membaca ulang: `docs/mirrors.md`.

## Fase 1 · Probabilistic baseline — PASSED (sintetis + data nyata WDBC)
- [x] Tetapkan satu tugas klasifikasi kecil dengan label dan definisi target yang eksplisit.
- [x] Buat baseline prior/majority dan logistic regression.
- [x] Buat small MLP sebagai pembanding, bukan asumsi bahwa MLP pasti lebih baik.
- [x] Definisikan output distribusi multiclass yang jumlah probabilitasnya 1.
- [x] Implementasikan Brier Score, NLL/log loss, accuracy, dan confusion matrix.
- [x] Buat split train/validation/probability-calibration/conformal-calibration/test.
- [x] Simpan seed, config hash, dataset revision, dan SHA256.
- [x] Catat hasil di `runs/001-probability-baseline/metrics.json`.
- [x] Tulis `USABLE.md` dan lulus Gate 1.
- [x] Ulangi pipeline yang sama pada dataset nyata berlisensi jelas
  (WDBC, UCI ID 17, CC BY 4.0) dengan definisi label dan split tercatat:
  `runs/002-wdbc-baseline/metrics.json` dan `runs/002-wdbc-baseline/REPORT.md`.

Catatan: dua tugas, satu seed di run 001/002, lalu diulang pada 10 seed
(`runs/004-seed-sweep/`). Tugas sintetis (`synthetic-gaussian-blobs-v1`)
memverifikasi pipeline; WDBC adalah bukti pertama pada data pihak ketiga.
Pada 10 seed, validasi memilih logistic 10/10 di sintetis tetapi hanya
6/10 di WDBC (MLP 4/10), dan akurasi rata-rata kedua arsitektur di WDBC
sama (0,9649); yang membedakan hanya NLL (logistic 0,1189 vs MLP 0,1846).
Bootstrap berpasangan per seed (logistic − MLP pada split yang sama,
`paired_logistic_vs_mlp` di `summary.json`) memberi selisih NLL −0,1007
(CI 95 % −0,1459 sampai −0,0589) di sintetis dan −0,0657 (−0,1041 sampai
−0,0282) di WDBC, sedangkan selisih accuracy +0,0342 (0,0150–0,0517) di
sintetis dan 0,0000 (−0,0070 sampai 0,0070) di WDBC — jadi logistic lebih
akurat hanya di sintetis, dan di WDBC kedua arsitektur seri.
Temperature menurunkan NLL tetapi rata-rata ECE naik di kedua tugas.

Batas akurasi tugas sintetis sudah diukur: pusatnya hanya terpisah sekitar
1,85 simpangan baku, jadi pengklasifikasi Bayes pun cuma mencapai 0,7165
(Monte Carlo 200.000 sampel, `runs/018-bayes-ceiling/`). Rata-rata model
0,7175 berarti sudah di batas, dan pita 80–99,9 % tidak mungkin dicapai
tanpa mengubah data. Untuk pita itu, pemisahan pusat harus 1,4× (batas
0,8339) atau 2× (batas 0,9413); itu dataset baru, bukan model baru. Tugas
sintetis tetap dipakai sebagai pemeriksaan pipeline; klaim akurasi datang
dari WDBC (0,9667 rata-rata 10 seed).
Tidak ada klaim di luar kedua dataset itu, dan test WDBC hanya 57 sampel.

## Fase 2 · Calibration, uncertainty, conformal — SEBAGIAN
- [x] Implementasikan temperature scaling pada calibration split yang terpisah.
- [x] Hitung ECE dengan definisi/binning yang terdokumentasi.
- [x] Simpan reliability bins (index, batas, count, mean confidence, accuracy)
  ke `metrics.json`. Tersedia di `runs/001-probability-baseline` dan
  `runs/002-wdbc-baseline` untuk kondisi sebelum dan sesudah kalibrasi.
  Diagram sebagai gambar belum dibuat.
- [x] Implementasikan split-conformal pada conformal-calibration split.
- [x] Tetapkan nominal coverage sebelum final test (0,90).
- [x] Ukur empirical coverage dan average prediction-set size pada test
  (sintetis: 0,9083 dan 1,80; WDBC: 0,8947 dan 0,895).
- [x] Tangani prediction set kosong di policy abstain: sampel dengan set
  kosong selalu abstain dan dihitung terpisah. WDBC: 6/57 abstain,
  selective risk 0 pada 51 sampel yang dijawab (policy `max_prob` saja:
  0 abstain, selective risk 0,0175). Sintetis: 0 set kosong.
- [x] Implementasikan abstain berdasarkan policy yang tervalidasi (ambang 0,60).
- [x] Implementasikan OOD/unbound baseline (`jeumpa-decide::ood`): skor
  `1 - max_prob` dan RMS fitur terstandardisasi, ambang dari split
  validation pada target false-positive 0,05.
- [x] Ukur false-positive pada test dan false-negative pada dua set
  unbound tercatat. Bukti: `runs/002-wdbc-baseline/metrics.json` bagian
  `ood`.
- [x] Ganti set unbound sintetis dengan data OOD nyata: WDBC Prognostic
  (UCI ID 16, CC BY 4.0) di `data/wdbc-prognostic/`. 156 dari 198 baris
  mengulang vektor fitur WDBC dan dibuang saat evaluasi; 42 kasus diukur.
  Hasil: deteksi 2/42 (FNR 0,952) untuk `1 - max_prob` dan 6/42
  (FNR 0,857) untuk RMS fitur, dengan FPR test tetap 0,105 dan 0,070.
  Bukti: `runs/002-wdbc-baseline/metrics.json` bagian `ood`, dan
  `runs/004-seed-sweep/REPORT.md` untuk 10 seed.
- [ ] Naikkan kemampuan deteksi OOD: kedua detektor masih melewatkan
  >85% kasus eksternal nyata. Calon: skor jarak Mahalanobis, k-NN
  distance, atau ensemble; belum diukur.
- [x] Catat Brier/NLL/ECE sebelum dan sesudah calibration.
- [x] Hitung interval kepercayaan 95 % untuk rata-rata accuracy, NLL, ECE,
  dan coverage pada 10 seed: percentile bootstrap (10.000 resampel, seed
  sebagai unit) plus Wilson per seed sebagai pemeriksaan. Bukti:
  `runs/004-seed-sweep/summary.json` bagian `confidence_intervals` dan
  bagian "Interval kepercayaan 95 %" di `runs/004-seed-sweep/REPORT.md`.
- [x] Ukur varians prosedur split berulang (repeated k-fold); bootstrap
  hanya meresampel 10 split yang ada, jadi varians rasio split belum
  terukur. Desain 5 lipatan × 5 pengulangan pada dataset tetap, bukti
  `runs/014-repeated-kfold/`. Hasil: bootstrap 10 seed lebih sempit
  2,1–2,5× untuk ECE dan coverage, 1,4–1,6× untuk NLL, dan hampir sama
  untuk accuracy.
- [x] Tulis `USABLE.md` dan lulus Gate 2 dengan batas yang dinyatakan:
  OOD diukur pada kohort eksternal nyata (FNR masih tinggi); set conformal kosong sudah
  terhubung ke policy abstain.

## Fase 3 · Rust inference dan ONNX — LULUS (dengan batas)
- [x] Tetapkan kontrak artefak model dan metadata: `docs/model-artifact.md`,
  `schemas/model-bundle.schema.json`, dan ADR-0004. Bundle berisi
  `model.json` (bobot, preprocessing, kalibrasi) dan `model.onnx`.
- [x] Ekspor model terpilih ke ONNX: `runs/002-wdbc-baseline/model.onnx`,
  opset 17, graph `MatMul → Add → Div → Softmax`, 685 byte, 62 parameter.
- [x] Jalankan inference ONNX di Rust: crate `jeumpa-onnx` dengan eksekutor
  terbatas tanpa dependensi (ADR-0004), bukan runtime ONNX umum.
- [x] Uji parity Python/Rust pada fixture yang sama: 57 baris test WDBC,
  114 nilai probabilitas, selisih maksimum 1,19e-7 (toleransi 1e-5),
  argmax identik 57/57, eksekusi ulang identik. Bukti:
  `runs/003-onnx-parity/parity.json` dan `metrics.json`.
- [x] Perluas kontrak ke MLP dan buktikan eksekutor Rust bukan hanya pada
  model linear: bundle `runs/005-wdbc-mlp/` (30→16 tanh→2, 530
  parameter), fixture yang sama, selisih maksimum 2,05e-12, argmax
  identik 57/57. Operator `Relu`/`Tanh` ditambahkan ke subset.
- [x] Implementasikan replay dengan model/config/input hash lintas proses:
  `./scripts/gate3.sh` menjalankan dua proses terpisah per kasus; digest
  output identik untuk linear (`6e1f0928…cb4a9`) dan MLP
  (`e729b850…1a28e3f`), dengan hash model, config, dan fixture dicatat.
- [x] Ukur latency CPU dan peak RAM: p95 batch 57 baris 0,0136 ms
  (linear) dan 0,0698 ms (MLP), p95 satu baris 0,00166/0,00311 ms, peak
  RAM 5.524/6.176 KB (`VmRSS`; host ini tidak menyediakan `VmHWM`, dan
  harness gagal bila RAM tidak terukur). Jauh di bawah target 500 ms dan
  1,5 GB.
- [x] Uji offline tanpa network access: replay di `unshare -rn` dengan
  probe TCP keluar gagal, output identik dengan run online.
- [x] Lulus Gate 3 dengan batas: semua syarat terukur di
  `runs/006-replay-latency-offline/`; latency/RAM diukur pada host
  2 vCPU/4 GiB, bukan perangkat acuan 8 GB, dan hanya untuk graph kecil.

## Fase 4 · Hierarchical/NCM — OPTIONAL, TAHAP B DIHENTIKAN

Rencana, urutan, dan syarat bukti: `docs/adr/0006-urutan-ncm-laya-kronos.md`.
NCM berarti Next-Concept Model. Kerjakan berurutan, satu tahap per waktu.

- [x] Tahap A · bukti di `runs/008-ncm-tokenizer/`: 1.024 vektor pada
  codebook acak ber-seed tetap, level 1/2/4 memberi mean MSE 2,116/1,700/
  1,554, semua 16 entri terpakai, 0,283 ms per 1.024 vektor (release), dan
  keluaran bin di dua proses sama dengan berkas yang di-commit.
- [x] Tahap A · NCM-1: tokenizer residual-VQ deterministik di `jeumpa-ncm`
  (codebook, encode/decode, tes round-trip, kode stabil antar-jalan,
  penolakan input non-finite). Selesai: `ResidualVq` dengan 10 tes unit,
  1 doctest, dan 3 tes integrasi. Kode dikunci pada nilai eksplisit,
  diulang di empat thread, dan dibuktikan sama di proses terpisah:
  `tests/stability.rs` menjalankan bin `ncm_codes` tiga kali sebagai
  proses anak dan membandingkan keluarannya dengan fixture golden
  `crates/jeumpa-ncm/data/golden-tokenizer.txt`. Belum ada klaim metrik,
  dan codebook belum dilatih.
- [x] Tahap B · NCM-2 diukur dan **dihentikan**: predictor coarse-to-fine
  dan early exit sudah ada (`jeumpa-ncm::predictor`) dan diuji pada 10 seed
  sintetis + WDBC di `runs/004-ncm-baseline/`, path kanonik yang ditetapkan
  §7 rancangan. `runs/009-ncm-baseline/` menyimpan run pertama 2026-12-05
  secara utuh sebagai arsip: angka per seed identik dengan 004, hanya nama
  sesi, latensi, dan metadata sesi berbeda. Hasil: NLL gabungan 0,7507/0,2277 versus logistic
  0,6709/0,1189, Brier lebih buruk > 1 stderr di kedua tugas, selective
  risk 0,2433/0,0382 versus 0,2069/0,0202. Parameter 530/3.472 (lulus
  batas), ECE dan coverage di dalam toleransi, tetapi tidak ada manfaat
  pada poin 5 rancangan. Gate 4 tetap `[ ]`; tidak ada lanjutan model yang
  lebih besar dari data ini. Rincian: `runs/004-ncm-baseline/REPORT.md`.
- [x] Pipeline codebook di luar predictor: `train/codebook.py` melatih
  residual k-means pada train split, menulis artefak `codebook.json`, dan
  mengukur rekonstruksi pada split held-out. 10 seed WDBC: final test MSE
  6,21 ± 1,15 (R² 0,777) versus 27,31 untuk codebook acak; train 3,66
  menunjukkan jarak overfit. Codebook Python bit-identik dengan
  `train_codebooks` Rust (`parity.json`). Bukti:
  `runs/012-codebook-reconstruction/`. Ini menutup celah "kualitas codebook
  belum diukur", bukan celah "NCM bermanfaat".
- [x] Sapu ukuran codebook 1/2/3 level x 8/16/32 entri pada WDBC:
  `runs/016-codebook-size-sweep/`. Semua 12 langkah menurunkan MSE final
  test di 10/10 seed, tetapi imbalan per parameter turun sekitar 23 kali.
  Level baru paling murah (E8 level 1→2: -3,59 MSE untuk 240 parameter);
  entri tambahan di level 3 paling mahal (L3 E16→E32: -0,93 MSE untuk
  1.440 parameter). L3-E8 (720 parameter, MSE 7,65) mengalahkan L1-E32
  (960 parameter, MSE 10,66). Tidak ada plateau di dalam grid; 4 level
  atau 64 entri tidak diukur, jadi tidak ada klaim di luarnya. Status
  Gate 4 tetap `[ ]`.
- [x] Ukur apakah informasi kelas bertahan setelah tokenisasi (probe yang
  diminta laporan 012): softmax regression yang sama dilatih pada fitur
  asli dan pada fitur hasil rekonstruksi, split dan seed sama, bukti
  `runs/017-tokenization-probe/`. Hasil 10 seed: akurasi 0,9509 versus
  0,9649 pada L3-E32 (bertahan 98,5 %), NLL 0,201 versus 0,119, Brier
  0,083 versus 0,056. Jadi kelas bertahan tetapi kualitas probabilitas
  turun di semua 9 sel. Lantai mayoritas 0,633. Gate 4 tetap `[ ]`.
- [x] Format simpan codebook yang stabil dan bisa dibaca ulang: `codebook.vq`
  format `jeumpa-residual-codebook` v1 (bit `f32` heksadesimal + checksum
  FNV-1a 64) ditulis `train/codebook.py`, dimuat
  `ResidualVq::from_text`, dan diverifikasi ulang oleh
  `crates/jeumpa-ncm/examples/codebook_reload.rs`. Di 10 seed, teks yang
  ditulis ulang byte-identik dan kode train yang dipulihkan sama
  (`serialization.json`). Spesifikasi: `docs/codebook-format.md`.
- [ ] Kembali ke predictor hanya jika ada rancangan baru: codebook yang
  lebih baik, tugas yang lebih besar, atau justifikasi biaya yang berbeda.
  Percobaan ulang dengan ambang yang dilonggarkan tidak sah.
- [x] Tahap C · Laya: harness pembanding di `train/` dengan versi paket,
  lisensi, dan jumlah parameter dicatat; tidak menjadi dependensi crate
  dan tidak masuk jalur keputusan. Selesai pada fixture WDBC Gate 1:
  `laya` 0.5.12 (Apache-2.0, checkpoint 421M menurut model card), dua
  render teks, hasil di `runs/007-laya-comparison/`. Laya mengembalikan
  satu kelas untuk semua 57 baris (akurasi 0,4035 = mayoritas) dan lebih
  buruk dari baseline; dicatat sebagai kolaps, bukan kemampuan Laya.
- [x] Tetapkan baseline pembanding dari Fase 1–3: `runs/004-seed-sweep/`
  (10 seed sintetis + WDBC) dipakai sebagai pembanding Gate 1 oleh tahap B.
- [x] Implementasikan residual VQ/tokenizer hanya jika sesuai dengan tugas:
  dipakai sebagai codec NCM tahap A, bukti di `runs/008-ncm-tokenizer/`.
- [x] Uji hierarchical predictor dan coarse-to-fine inference.
- [x] Uji early exit; laporkan trade-off latency vs Brier/NLL/ECE/coverage.
- [x] Buktikan manfaat pada held-out data sebelum menambah kompleksitas —
  terbukti **tidak ada manfaat**, jadi kompleksitas tidak dipertahankan.
- [x] Jaga total parameter gabungan ≤40M (terhitung 530 dan 3.472).
- [ ] Gate hanya lulus jika ada peningkatan atau trade-off yang jelas dan dapat diterima (tidak lulus).

## Fase 5 · Domain extension: time-series/market

Dataset, target, horizon, dan aturan pembanding ditetapkan di ADR-0007
(Bitstamp BTC/USD 1 menit via Kaggle, CC BY-SA 4.0). Data sudah diunduh
(versi 802) dan dipin di `configs/datasets.yaml`.

- [x] Unduh dataset ADR-0007, pin versi dan SHA256 di
  `configs/datasets.yaml`, lalu catat baris yang dibuang: 7.852.603 baris,
  1.312.419 dibuang (volume 0 dan OHLC identik), 6.540.184 dipertahankan.
- [x] Tahap D · Kronos sebagai pembanding: data OHLCV berlisensi, split
  kronologis, anti-lookahead, dan baseline per horizon ada; Kronos-mini
  diukur pada horizon 5, 60, dan 1.440 menit (`runs/020-kronos-comparison/`,
  `runs/026-kronos-1440/`), dan Kev-0.8B pada dua baris 1.440 menit yang
  sama (`runs/027-kev-1440/`). Bobot tidak disimpan di repo; nama, versi,
  dan lisensi dicatat di `configs/comparators.yaml`. Batas: horizon 1.440
  baru 2 dari 4 baris, Kev hanya melihat 32 bar, dan tidak ada klaim
  performa dari sampel sekecil itu.
- [x] Tahap D · jalur skor bersama untuk model luar: `phase5_scores` menulis
  `plan.csv` (baris test berlabel + ambang train), melatih baseline pada
  baris yang sama, dan menilai `predictions.csv` dengan Brier, NLL, ECE,
  akurasi, dan cakupan. Kontrak, daftar pembanding
  (`configs/comparators.yaml`), dan batasnya di `docs/comparators.md`.
  Angka ada di `runs/020-kronos-comparison/`.
- [x] Tahap D · Kronos-mini diukur pada horizon 5 dan 60 menit (jalur
  Monte Carlo per baris, CPU, konteks 512 bar). Hasil pada baris rencana
  yang sama dengan baseline: horizon 5 menit dengan 16 jalur (14 Desember
  2026) Brier 0,5670 / NLL 2,2811 / ECE 0,1120 / akurasi 0,5892 (297 baris)
  versus baseline 0,6076 / 1,0152 / 0,1154 / 0,5233 (300 baris); dengan 4
  jalur hasilnya 0,6191 / 5,1433 / 0,1684 / 0,5556. Horizon 60 menit dengan
  4 jalur 0,8500 / 9,4146 / 0,3063 / 0,4250 (40 baris) versus baseline
  0,6068 / 1,0139 / 0,1298 / 0,5100. Jadi pada 5 menit Kronos menang Brier,
  ECE, dan akurasi tetapi kalah NLL; pada 60 menit semua kalah. Bukti:
  `runs/020-kronos-comparison/`. Horizon 1.440 menit baru 2 dari 4 baris
  dengan 2 jalur (`runs/026-kronos-1440/`).
- [x] Definisikan target, horizon, unit, dan label secara eksplisit:
  `r(t,H) = ln(close(t+H)/close(t))`, H 5/60/1440 menit, gerbang di 60
  menit, kelas dari kuantil train. Tercatat di ADR-0007 §3–§4 dan
  `runs/015-phase5-split/summary.json` bagian `target`.
- [x] Buat baseline sederhana untuk setiap horizon: prior kelas train dan
  softmax regression (15 parameter) dilatih per horizon pada split dari
  `015`, dengan normalisasi train-only dan evaluasi pada semua baris
  berlabel. Split test, Brier logistic 0,6103/0,5997/0,5948 dan NLL
  1,0191/1,0046/0,9957 untuk 5/60/1440 menit, versus prior
  0,6631/0,6628/0,6609 dan 1,0933/1,0928/1,0901. Bukti:
  `runs/019-phase5-baseline/`.
- [x] Evaluasi distribusi, bukan hanya arah naik/turun: Brier, NLL, dan ECE
  15 bin dilaporkan per peran split di `runs/019-phase5-baseline/`.
- [x] Split data secara kronologis dan uji anti-lookahead: batas tahun
  ADR-0007 §5 (train 2012–2018, 2019/2020/2021, test 2022+), embargo
  1.440 bar, aturan celah 5 menit, dan enam uji anti-lookahead lulus.
  Bukti: `runs/015-phase5-split/`, 12 tes unit di `jeumpa-market`.
- [x] Tambahkan spread, fee, slippage, dan latency pada backtest:
  `./scripts/phase5-backtest.sh` menulis `runs/030-phase5-backtest/`
  (biaya dasar fee 20 bps + spread 1 bps + slippage 5 bps per sisi, latency
  1 bar, ambang dipilih di validation, sensitivitas biaya/latency).
- [x] Ukur calibration drift dan performa per regime: `runs/030-phase5-backtest/`
  melaporkan Brier/NLL/ECE/akurasi per tahun 2022–2026, porsi kelas `flat`,
  dan bendera kegagalan untuk ketiga horizon.
- [x] Risk gate pustaka: `jeumpa_market::risk` (`RiskLimits`, `RiskState`,
  `check_stake`) memeriksa batas stake, eksposur total, dan rugi harian; 6 tes
  unit. Tanpa I/O, tetap terpisah, dan tidak terhubung ke eksekusi order.
  Backtest 030 tetap offline dan tidak mengeksekusi transaksi.
- [ ] Gate 5 belum lulus: coverage, prediction-set size, abstain, dan
  temperature scaling time-series belum diukur; risk gate belum dihubungkan
  ke backtest.

## Fase 6 · Serving
- [x] CLI untuk structured prediction: `jeumpa-serve predict --bundle ...`.
- [x] API lokal: `POST /predict` plus rute kompatibilitas OpenAI, Anthropic,
  dan Ollama, semuanya di atas `Bundle::predict` yang sama.
- [x] Validasi response dengan JSON Schema: `jeumpa-serve decide`,
  `predict --decision`, `POST /decision`, dan `POST /v1/decide`
  mengeluarkan objek keputusan yang diperiksa terhadap
  `schemas/decision.schema.json` sebelum dicetak atau dikirim. `/v1/decide`
  adalah nama berversi dengan badan yang sama; envelope `state`/`question`
  belum dibaca. Tes: `crates/jeumpa-serve/tests/decide.rs` dan
  `tests/http.rs`. Bukti terukur: `./scripts/decision-schema.sh` menulis
  `runs/025-decision-schema/` (10/10 pemeriksaan lolos, termasuk dua
  kontrol negatif). Permintaan (request) belum diperiksa terhadap skema
  permintaan; itu tetap tugas terpisah.
- [x] Pastikan endpoint keputusan tidak memanggil LLM atau jaringan keluar
  (kode memakai `std::net` dan `jeumpa-onnx` saja).
- [x] Dataset replay dari interaksi, checkpoint, dan pemulihan otomatis
  (`crates/jeumpa-serve/src/learn.rs`, 13 tes). Bobot tidak berubah saat
  inference; `learn export` menyiapkan data untuk training offline.
- [x] Self-training otonom offline dengan gerbang promosi (ADR-0010):
  `./scripts/self-train.sh` membangun replay dari split WDBC (285 baris
  berlabel, 227 tanpa label, 221 label semu dari prediksi bundle lama di atas
  ambang 0,90), melatih kandidat, mengekspor ONNX, lalu menilainya pada 57
  baris test berlabel. Hasil `runs/028-self-training/`: kandidat Brier
  0,023053 / NLL 0,032529 / ECE 0,018000 / akurasi 0,982456 versus bundle
  lama 0,019805 / 0,029052 / 0,018375 / 0,982456. Gerbang menahan kandidat
  karena Brier dan NLL tidak lebih rendah; bundle layanan tetap
  `runs/002-wdbc-baseline`. Rincian: `docs/self-training.md`.
- [ ] Promosi otomatis kandidat yang lolos gerbang ke direktori layanan, dan
  ukur sensitivitas ambang keyakinan serta rasio label semu. Saat ini
  kandidat yang lolos disalin ke `promoted/` dan menunggu review.
- [ ] WASM hanya setelah runtime CPU stabil.

## Fase 7 · Agen dan tooling — KERANGKA SELESAI (dengan batas)

Crate `jeumpa-agent` (ADR-0009) berisi sandbox, diff, audit, alur
usul → review → terapkan, dan loop pemilih tindakan berbasis aturan. Bukti:
`runs/023-agent-sandbox/` dan `runs/024-action-loop/`.

- [x] Tool loop dalam sandbox: CLI `plan`, `review`, `apply`, `audit`
  berjalan pada satu akar direktori; jalur absolut, `..`, `.jeumpa/`, dan
  symlink keluar ditolak. Alur penuh dijalankan di `unshare -rn` setelah
  probe keluar gagal (`runs/023-agent-sandbox/metrics.json`).
- [x] Diff review wajib: `plan` menulis unified diff tanpa mengubah berkas
  kerja, dan `apply` menolak tanpa review `approve` (kode 2) atau bila
  berkas basi. Diff uji: `runs/023-agent-sandbox/changes.diff`.
- [x] Audit log dan izin eksplisit: setiap langkah masuk
  `.jeumpa/audit.jsonl` dengan rantai hash SHA-256; menyunting satu baris
  membuat log gagal dibuka. Review dicatat dengan nama, dan penerapan kedua
  ditolak.
- [x] Tidak ada akses otomatis ke uang nyata atau kredensial: crate tidak
  membaca kredensial, tidak memakai jaringan, dan hanya menulis teks di
  dalam akar sandbox.
- [x] Loop pemilih tindakan: `loop` memilih usul, review, terapkan, atau
  berhenti dari keadaan di audit log, bisa dilanjutkan tanpa mengulang
  rencana, dan hanya meng-approve jalur di `--allow` dengan isi di bawah
  `--max-bytes` (`runs/024-action-loop/`). Batas: aturannya tetap, bukan
  model terlatih.
- [ ] Model pemilih tindakan terlatih, izin per alat, diff binari/rename,
  review dengan identitas terautentikasi, dan rollback atomik — belum ada.

## Rilis 0.2.0 — SIAP KIRIM (dengan batas)
- [x] Versi workspace 0.2.0 dan entri `CHANGELOG.md` untuk rilis ini.
- [x] `docs/release.md`: artefak, daftar periksa, langkah tag, batas, rollback.
- [x] README berisi ringkasan pakai, shipping, peta dokumen, dan batas; enam
  README bahasa tidak lagi menyatakan Gate 6 terbuka atau Gate 7 ditunda.
- [x] `docs/api.md` menyebut Gate 6 lulus dengan batas, bukan target kosong.
- [x] `./scripts/verify.sh` hijau sebelum tag.
- [x] Push fast-forward ke GitHub, GitLab, dan Codeberg, lalu baca ulang
  `main` dan tag `v0.2.0` di ketiganya (`docs/mirrors.md`).
- [x] Rilis 0.3.0: server HTTP konkuren dan loop pemilih tindakan kini
  punya bukti; versi dinaikkan ke 0.3.0, tag `v0.3.0` dipush ke ketiga
  remote. Gate 4 dan Gate 5 tetap terbuka.

## Rilis 0.4.0 — finalisasi (dengan batas)
- [x] Versi workspace 0.4.0 dan entri `CHANGELOG.md`.
- [x] Endpoint Ollama `HEAD /`, `GET /api/version`, dan `POST /api/show`
  beserta tes di `tests/compat.rs` (berkas itu 20 tes).
- [x] Panduan kontribusi: bagian "Contributing" di enam README,
  `CONTRIBUTING.md` lengkap dengan alur pull request, dan tautan ke templat
  `.github/`.
- [x] Risk gate pustaka di `jeumpa-market` dengan 6 tes unit.
- [x] Audit dokumen untuk rute Ollama dan status risk gate.
- [x] `./scripts/verify.sh` hijau sebelum tag.
- [x] Push fast-forward ke GitHub, GitLab, dan Codeberg (tanpa force);
  status dibaca ulang di `docs/mirrors.md`.

## Status final 0.4.0 — yang sengaja belum dikerjakan
- Gate 4 (NCM) tetap terbuka karena hasil negatif; butuh rancangan baru
  sebelum mencoba lagi.
- Gate 5 butuh coverage, prediction-set size, abstain, dan temperature
  scaling time-series, serta integrasi risk gate ke backtest.
- OOD butuh detektor yang lebih kuat (riset; belum diukur).
- WASM, akun per pengguna, TLS, batas laju, envelope `state`/`question`,
  promosi otomatis self-training, model agen terlatih, izin per alat, diff
  binari/rename, review terautentikasi, dan rollback atomik tetap menjadi
  batas rilis, bukan janji v1.
- Attention dan crate `jeumpa-aceh` tidak ada di snapshot ini.

## Optimisasi opsional, bukan prioritas
- [ ] Q4/ternary quantization setelah model baseline ada dan benchmark menunjukkan bottleneck.
- [ ] Transformer/NCM hanya setelah pembanding probabilistik.
- [ ] Kronos-small hanya untuk domain time-series dan setelah baseline.
- [ ] GPU/Kaggle hanya bila training CPU tidak efisien; jangan memakai GPU untuk evaluasi yang bisa dilakukan di CPU.

## Bukan target v1
- [ ] Chatbot generatif sebagai inti.
- [ ] LLM miliaran parameter.
- [ ] OCR/vision.
- [ ] Mobile native.
- [ ] MoE penuh.
- [ ] Eksekusi uang nyata otomatis.
