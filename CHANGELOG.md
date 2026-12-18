# Changelog

Mengikuti Keep a Changelog. Versi naik setelah gate lulus, bukan setelah
setiap perubahan dokumentasi.

## [Unreleased]

## [0.4.0] — 2026-12-18

Rilis finalisasi dari 0.3.0 ke 0.4.0. Isinya: endpoint kompatibilitas
Ollama untuk `ollama list`/`show`/`run`, risk gate murni di
`jeumpa-market`, panduan kontribusi dan pull request, serta audit dokumen
untuk rute dan status terbaru. Gate 4 dan Gate 5 tetap terbuka dengan
batas yang ditulis di `docs/criteria.md`; jalur keputusan Fase 6 tidak
berubah.

### Added
- Endpoint Ollama `HEAD /`, `GET /api/version`, dan `POST /api/show` di
  `jeumpa-serve` agar `ollama list`, `ollama show`, dan `ollama run`
  berjalan tanpa penyambung, beserta tes di `tests/compat.rs` (berkas itu
  20 tes).
- Risk gate murni Fase 5 di `jeumpa-market::risk` (`RiskLimits`,
  `RiskState`, `check_stake`): menolak stake non-finite/non-positif, stake
  di atas batas posisi, eksposur total di atas batas, dan rugi harian yang
  mencapai batas. Tanpa I/O, tanpa eksekusi order, 6 tes unit. Belum
  dihubungkan ke backtest; Gate 5 tetap terbuka.
- Panduan kontribusi lengkap di `CONTRIBUTING.md` (setup, branch, commit,
  pull request, review, issue, keamanan, ADR), bagian "Contributing" di
  enam README, dan tautan ke templat PR/issue di `.github/`.
- Backtest Fase 5 dengan biaya eksplisit (fee, spread, slippage, latency)
  dan laporan per rezim/drift untuk baseline logistic: modul
  `jeumpa_market::backtest`, contoh `phase5_backtest`, skrip
  `./scripts/phase5-backtest.sh`, asumsi di
  `configs/phase5-backtest.yaml`, dan bukti di
  `runs/030-phase5-backtest/`. Jalur keputusan Fase 6 tidak diubah.

### Changed
- Audit dokumentasi 0.4.0: rute Ollama `HEAD /`, `/api/version`, dan
  `/api/show` dicatat di `docs/deploy.md`, `docs/api.md`,
  `docs/integrations.md`, `docs/criteria.md`, dan
  `crates/jeumpa-serve/USABLE.md`; status risk gate diperbarui di
  `README.md`, `TODO.md`, `docs/criteria.md`, `docs/blueprint.md`,
  `docs/architecture.md`, dan `crates/jeumpa-market/USABLE.md`. Tabel
  endpoint di `docs/api.md` kini menandai `/v1/models` dan `/health`
  sebagai ada, bukan rencana. Bukti `runs/022-decision-offline/`
  dijalankan ulang sehingga keluarannya memakai format eksponen terbaru
  (sebelumnya masih format nol panjang).

### Fixed
- Perbaikan README i18n Aceh, Jepang, dan Tionghoa (ace, ja, zh).

## [0.3.0] — 2026-12-15

Rilis ini menaikkan versi dari 0.2.0 ke 0.3.0 karena server HTTP kini
melayani koneksi konkuren dengan bukti, dan `jeumpa-agent` punya loop
pemilih tindakan berbasis aturan dengan bukti. Gate 4 dan Gate 5 tetap
terbuka. Angka latensi HTTP ada di `runs/029-http-latency/`, bukti loop di
`runs/024-action-loop/`.

### Added
- Kunci API opsional (`--api-key` / `JEUMPA_API_KEY`) untuk `jeumpa-serve
  serve`.
- Rute `POST /v1/decide` sebagai nama berversi untuk `POST /decision`.
- Loop pemilih tindakan berbasis aturan di `jeumpa-agent` (`loop`).
- Bukti latensi HTTP satu dan dua permintaan bersamaan di
  `runs/029-http-latency/` dengan alat ukur `examples/http_latency.rs` dan
  skrip `./scripts/http-latency.sh`.

### Changed
- Server HTTP melayani beberapa koneksi sekaligus, satu utas per koneksi.

### Fixed
- Audit klaim Gate 7 di dokumen: `docs/adr/0009-agen-sandbox-diff-audit.md`
  kini menyebut lima modul (`sandbox`, `diff`, `audit`, `agent`, `action`)
  dan 34 tes; `docs/architecture.md` dan `docs/release.md` menyebut loop
  pemilih tindakan dan tidak lagi menyebut `jeumpa-serve` sebagai kerangka
  kosong. Semua angka Gate 7 cocok dengan `runs/023-agent-sandbox/` dan
  `runs/024-action-loop/`.
- Probabilitas di bawah `1e-4` dicetak dengan bentuk eksponen
  (`2.4613577e-26`) di `jeumpa-serve predict`, `predict --decision`,
  `decide`, dan bentuk protokol HTTP. Sebelumnya keluarannya deretan nol
  sepanjang 27 digit. Ambangnya sama di `jeumpa-decide` dan `jeumpa-serve`,
  dan ada tes di kedua crate.
- `docs/testing.md` kini memuat perintah `jeumpa-serve predict` beserta dua
  contoh yang bisa dijalankan, dan skrip `agent-action-loop.sh`.

### Changed
- README utama dan kelima terjemahan (`docs/i18n/`) kini memuat angka
  latensi CLI dari `runs/021-cli-latency/` beserta batas hostnya: 4 vCPU,
  8 GiB, gVisor, bundle WDBC 62 parameter. Muat bundle p50 0,082 ms, satu
  baris `predict` 0,0038 ms, satu baris `decide` 0,0257 ms, satu proses
  penuh p50 3,19/3,30 ms, sebaran antar tiga jalan sampai ±0,7 ms. Host
  itu berbeda dari host Gate 3, jadi yang boleh dibandingkan bentuknya.
- Server HTTP `jeumpa-serve` melayani beberapa koneksi sekaligus: setiap
  koneksi berjalan di utasnya sendiri dan `Bundle` dipakai bersama tanpa
  kunci karena hanya dibaca. Tidak ada dependensi baru. Jalur `--data`
  tetap serial karena mengubah bundle dan menulis checkpoint. Dua tes baru
  di `tests/http.rs` mengirim dua permintaan bersamaan dan membuktikan
  koneksi yang diam tidak menahan koneksi kedua; crate kini 63 tes.

### Added
- Latensi HTTP `jeumpa-serve` diukur untuk satu permintaan dan dua
  permintaan bersamaan: contoh `http_latency`, skrip
  `./scripts/http-latency.sh`, dan bukti tiga kali jalan di
  `runs/029-http-latency/`. Pada host gVisor 4 core / 8 GiB dengan bundle
  WDBC, satu permintaan `/predict` p50 0,864 ms dan `/decision` p50
  0,928 ms; dua permintaan bersamaan p50 1,410 ms dan 1,800 ms per
  permintaan. Batas: tanpa TLS, keep-alive, atau lebih dari dua klien.
  `docs/deploy.md` tidak lagi menyebut latensi HTTP belum diukur.
- Self-training otonom offline dengan gerbang promosi: `./scripts/self-train.sh`
  dan contoh `jeumpa-serve` bernama `self_train` (`simulate`, `fit`, `judge`).
  Replay dibangun lewat modul `Learning`; baris tanpa label hanya diberi label
  semu dari prediksi bundle lama bila probabilitas teratas ≥ 0,90; kandidat
  hanya dipromosikan bila Brier dan NLL lebih rendah dan ECE < 0,15 pada data
  berlabel asli. Hasil pertama `runs/028-self-training/`: pada 57 baris test
  WDBC kandidat Brier 0,023053 / NLL 0,032529 / ECE 0,018000 / akurasi 0,982456
  versus bundle lama 0,019805 / 0,029052 / 0,018375 / 0,982456, jadi gerbang
  menahan kandidat dan bundle layanan tetap `runs/002-wdbc-baseline`. Aturan:
  ADR-0010; cara jalan dan batas: `docs/self-training.md`.
- Kev-0.8B (Apache-2.0, LoRA + kepala di atas Qwen3.5-0.8B-Base, 752,9 M
  parameter) diukur pada baris `plan.csv` yang sama dengan Kronos dan
  baseline, `runs/027-kev-1440/`. Dua dari empat baris, cakupan 0,5: Brier
  0,6419 / NLL 1,0859 / ECE 0,0051 / akurasi 0,5000. ECE-nya paling kecil
  dari ketiga model, tetapi probabilitas tertingginya hanya 0,52, jadi satu
  baris benar dan satu salah. Harness baru `train/kev_compare.py` memakai
  paket `kev` dan menulis kontrak `predictions.csv` yang sama. Batas:
  konteks hanya 32 bar (512 bar menjadi 28.865 token, di atas konteks
  tervalidasi 8.192), bf16 dipakai karena mesin 8 GiB, dan bar deret harga
  berada di luar domain latih Kev. Bukti:
  `runs/027-kev-1440/REPORT.md`, `configs/comparators.yaml`,
  `docs/comparators.md`, `docs/criteria.md`.
- Kronos-mini diukur pada horizon 1.440 menit dengan sampel kecil,
  `runs/026-kronos-1440/`: 4 baris direncanakan, 2 baris selesai dengan 2
  jalur, cakupan 0,5. Hasil Kronos Brier 1,0000 / NLL 13,8155 / ECE 0,5000 /
  akurasi 0,5000 versus baseline 0,5633 / 0,9532 / 0,3292 / 0,7500 pada 4
  baris. Kedua ramalan Kronos `flat` dengan `p_flat` 1,0. Satu panggilan
  Kronos hanya men-decode `max_context` langkah, jadi
  `train/kronos_compare.py` mendapat opsi `--rollout-blocks`: 1.440 menit
  dijalankan sebagai blok 512 + 512 + 416 menit. Ini bukti kelayakan jalan,
  bukan perkiraan performa; `runs/020-kronos-comparison/REPORT.md`,
  `docs/comparators.md`, `docs/criteria.md`, dan `TODO.md` menyebut batas
  itu.
- Rute `POST /v1/decide` di `jeumpa-serve`: nama berversi untuk balasan
  `POST /decision`. Badan dan policy-nya sama (`{"features": [...]}` dengan
  `threshold`/`no_abstain` opsional), kepala keputusan tetap dari
  `jeumpa-decide`, dan keluarannya diperiksa terhadap
  `schemas/decision.schema.json` sebelum dikirim. Tes
  `v1_decide_returns_the_schema_checked_decision_object` memastikan badan
  balasannya identik dengan `/decision` selain `metadata.ms`, dan tes
  `v1_decide_checks_the_method_policy_and_bad_input` menutup 405, policy
  salah (400), dan abstain. Envelope `state`/`question` di `docs/api.md`
  belum diterapkan; `docs/api.md`, `docs/deploy.md`, dan `USABLE.md`
  menyebut batas itu. Bukti skema di `runs/025-decision-schema/` naik dari
  9/9 menjadi 10/10 pemeriksaan.
- Bukti validasi skema untuk keluaran `jeumpa-serve`: contoh
  `schema_evidence` dan skrip `scripts/decision-schema.sh` menulis
  `runs/025-decision-schema/`. Skema dibaca dari
  `schemas/decision.schema.json` saat jalan, bukan dari salinan; 10 dari 10
  pemeriksaan lolos pada 2026-12-14 — CLI `decide`, CLI `predict
  --decision`, `POST /decision` (jawaban dan abstain), `POST /v1/decide`,
  masukan salah (400), 57 baris fixture, dan dua kontrol negatif yang
  membuktikan validator menolak bentuk pendek `predict` dan objek tanpa
  `uncertainty`/`decision`/`metadata`. Ini menutup kotak Gate 6 dengan bukti
  di `runs/`, bukan hanya dengan tes.
- Kunci API sederhana di `jeumpa-serve serve`: `--api-key <kunci>` atau
  variabel lingkungan `JEUMPA_API_KEY`. Bila kunci dinyalakan, setiap
  permintaan selain `GET /health` harus membawa
  `Authorization: Bearer <kunci>` atau `X-API-Key: <kunci>`; kunci yang hilang
  atau salah dijawab `401` dengan `WWW-Authenticate: Bearer`, dan badan
  permintaan tidak diproses. Perbandingan kunci berjalan tanpa berhenti di
  byte pertama yang berbeda. Tanpa kunci, endpoint tetap terbuka seperti
  sebelumnya, dan server mencetak peringatan saat mulai. Tidak ada
  dependensi baru dan jalur keputusan Fase 6 tidak berubah. Enam tes baru di
  `tests/http.rs` (crate kini 71 tes).
- Loop pemilih tindakan berbasis aturan di `jeumpa-agent` (`src/action.rs`,
  perintah `loop`). Setiap langkah memilih satu tindakan dari keadaan di
  audit log: usul rencana berikutnya, review transaksi terbuka, terapkan
  transaksi yang sudah di-approve, atau berhenti. `approve` hanya bila
  semua jalur ada di bawah prefiks `--allow` dan isi baru di bawah
  `--max-bytes`; selain itu `reject` dan berkas kerja tidak disentuh.
  Pilihan dicatat sebagai baris `select`, dan indeks rencana dibaca ulang
  dari log sehingga jalan ulang tidak mengusulkan rencana yang sama. Ini
  aturan tetap, bukan model terlatih, dan jalur keputusan Fase 6 tidak
  berubah. Bukti: `runs/024-action-loop/` dari
  `./scripts/agent-action-loop.sh` di dalam `unshare -rn` (8 langkah, 2
  approve, 1 reject, 2 terapkan, 16 catatan audit, jalan ulang 0 langkah).
  Tes crate menjadi 34.

## [0.2.0] — 2026-12-13

Rilis pertama yang bisa dipasang: satu biner `jeumpa-serve` dengan CLI dan
HTTP untuk prediksi dan keputusan, dan satu biner `jeumpa-agent` untuk
perubahan berkas yang dibatasi sandbox. Gate 0–3 dan 6 lulus dengan batas,
kerangka Gate 7 lulus dengan batas, Gate 4 dan 5 tetap terbuka. Versi ini
menaikkan `[workspace.package].version` dari 0.1.0 ke 0.2.0. Daftar periksa
rilis, batas, dan langkah tag ada di `docs/release.md`.

### Added
- Kerangka agen Gate 7 di crate baru `jeumpa-agent` (ADR-0009): sandbox
  satu akar direktori, unified diff untuk setiap perubahan, review manusia,
  dan audit log berantai SHA-256. `plan` menulis diff tanpa menyentuh berkas
  kerja; `apply` menolak tanpa review `approve` dan menolak bila berkas
  berubah sejak usul. `review` hanya bisa sekali per transaksi; `audit`
  membaca ulang rantai dari disk. Crate ini tanpa dependensi pihak ketiga
  (SHA-256 dari `jeumpa-core`, pembaca JSON dari `jeumpa-onnx`), tanpa kode
  jaringan (`tests/no_network.rs`), dan tidak mengubah jalur keputusan
  Fase 6. Bukti: `runs/023-agent-sandbox/` (`metrics.json`, `changes.diff`,
  `audit.jsonl`, `REPORT.md`) dari `./scripts/agent-sandbox.sh`, yang
  menjalankan alur penuh di dalam `unshare -rn` setelah probe TCP keluar
  gagal; empat percobaan keluar ditolak dengan kode 2.
- `jeumpa-serve decide`: CLI yang memuat bundle dan mencetak objek keputusan
  sesuai `schemas/decision.schema.json` (`prediction`, `uncertainty`,
  `decision`, `metadata`). Probabilitas dari graph, `prediction_set` satu
  kelas teratas (belum ada kalibrator conformal, jadi `calibrated: false`),
  policy ambang Gate 2 dengan `--threshold` dan `--no-abstain`,
  `config_hash` SHA-256 `model.json` + `model.onnx`, dan `ms` terukur.
  Keluaran diperiksa terhadap skema sebelum dicetak. `predict --decision`
  memberi keluaran yang sama persis, sedangkan `predict` tanpa flag tetap
  mencetak bentuk pendek untuk endpoint HTTP dan lapisan protokol; satu tes
  menjaga bahwa bentuk pendek itu tidak diam-diam dianggap lolos skema.
  Validator tanpa dependensi baru di `jeumpa_decide::schema`, dipakai
  bersama skema yang di-commit; delapan tes di
  `crates/jeumpa-serve/tests/decide.rs` plus lima tes validator.
- Bukti latensi CLI: `examples/cli_latency.rs` dan `./scripts/cli-latency.sh`
  mengukur muat bundle, satu baris (`predict_line`, `decide_line`), dan satu
  proses penuh; hasil disimpan di `runs/021-cli-latency/` (`metrics.json`,
  tiga kali jalan, `REPORT.md`). Hasil utama: muat p50 0,082 ms, satu baris
  0,0038 ms, `decide` 0,0257 ms, proses penuh 3,2 ms. Batas: satu bundle 62
  parameter, tanpa HTTP, dan host-nya 4 core / 8 GiB, berbeda dari host
  Gate 3 (2 core / 4 GiB).
- `POST /decision` di `jeumpa-serve`: badan yang sama dengan `/predict`,
  balasan objek keputusan sesuai `schemas/decision.schema.json` yang
diperiksa sebelum dikirim. Policy dari badan dengan `threshold` dan
  `no_abstain`, nilai salah dijawab `400`. Tiga tes baru di `tests/http.rs`.
- Bukti jalur keputusan tanpa jaringan: `scripts/decision-offline.sh`
  menjalankan CLI `decide` di dalam `unshare -rn` dan menulis
  `runs/022-decision-offline/metrics.json` (keluar 0, keluaran lolos skema).
- Jalur skor bersama untuk model luar pada Fase 5: contoh
  `jeumpa-market/examples/phase5_scores.rs` menulis `plan.csv` (baris test
  berlabel, ambang kuantil train, aturan celah 5 menit) lalu menilai
  `predictions.csv` dari model mana pun dengan Brier, NLL, ECE, akurasi,
  dan cakupan. Kontrak dan batas di `docs/comparators.md`, daftar pembanding
  di `configs/comparators.yaml`.
- Harness Kronos `train/kronos_compare.py` (Kronos-mini, MIT, 4,1 M
  parameter, CPU): konteks 512 bar, `pred_len` sama dengan horizon, dan
  distribusi kelas dari beberapa jalur sampel karena Kronos hanya memberi
  ramalan titik. Hasil pertama di `runs/020-kronos-comparison/`: pada baris
  rencana yang sama, baseline menang Brier, NLL, dan ECE di horizon 5 dan
  60 menit (Brier 0,6076/0,6068 versus 0,6191/0,8500; NLL 1,0152/1,0139
  versus 5,1433/9,4146). Dengan 16 jalur pada horizon 5 menit (14 Desember
  2026, 297 baris yang sama) Kronos membaik ke Brier 0,5670 / NLL 2,2811 /
  ECE 0,1120 / akurasi 0,5892: menang Brier, ECE, dan akurasi, kalah NLL.
- Rute `POST /v1/systemone` di `jeumpa-serve`: protokol System One yang
  dipakai Kev (Apache-2.0) dan Jev. Pertanyaan `choice` dijawab dari
  probabilitas bundle, dengan nama pilihan dipetakan ke kelas dan
  dinormalkan ulang; `noul`, `score`, dan `box` ditolak `400` dengan
  `{"detail": ...}` karena model ini tidak punya jawaban bebas konteks.
  Tiga tes baru di `tests/compat.rs` dan satu contoh `curl` di
  `docs/integrations.md`. Belum ada perbandingan angka dengan Kev atau
  Jev: bobot Kev puluhan GB dan Jev butuh kunci.
- Batas akurasi tugas sintetis diukur: `train/bayes_ceiling.py` menghitung
  pengklasifikasi Bayes (pusat terdekat) dengan Monte Carlo 200.000 sampel,
  seed tetap, pustaka standar saja. Hasil: 0,7165 pada pusat sekarang,
  0,8339 bila pusat direntangkan 1,4×, dan 0,9413 bila 2×. Bukti:
  `runs/018-bayes-ceiling/summary.json` dan `REPORT.md`. Model 10 seed sudah
  di batas (0,7175), jadi pita 80–99,9 % tidak mungkin dicapai tanpa data
  baru; README dan TODO dicatat begitu.
- Putaran belajar dari interaksi di `jeumpa-serve` (`src/learn.rs`).
  `serve --data <dir>` menambahkan setiap prediksi ke `observations.jsonl`
  dengan kunci hash FNV-1a 64 dari fitur; baris ganda tidak ditulis, label
  kedua yang berbeda masuk `conflicts.jsonl` tanpa menimpa label pertama, dan
  masukan tidak sah ditolak sebelum menyentuh dataset. Baris terpotong
  dipindahkan ke `rejected.jsonl` saat dataset dibuka. `POST /feedback`
  menambah label sebenarnya, `GET /learn/status` melaporkan isi dataset dan
  kesehatan. Checkpoint menyimpan dataset, `model.json`, `model.onnx`, dan
  checksum; `restore` memakai checkpoint terbaru yang utuh dan melewati yang
  rusak. Bila p95 latency pada 20 sampel terakhir melewati 500 ms atau laju
  galat melewati 0,05, server memulihkan model dari checkpoint dan memuat
  ulang bundle. Bobot tidak berubah saat inference: `learn export` menulis
  baris berlabel untuk training offline. 13 tes baru di `tests/learn.rs`
  (47 tes di crate `jeumpa-serve`).

### Changed
- README diperbaiki agar tidak lagi menyatakan bahwa API keputusan belum ada
  atau Gate 6 masih terbuka; kedua pernyataan itu tidak benar sejak
  `decide` dan `POST /decision` dikirim. Bagian "Ship it" dan peta dokumen
  ditambahkan, roadmap Gate 6 menjadi "passed with stated limits", dan
  baris status "not established" hanya menyebut hal yang memang belum ada.
- `docs/release.md` ditambahkan sebagai daftar periksa rilis dan rollback.
- Lima README terjemahan (`docs/i18n/`) diselaraskan dengan README
  Inggris. Bagian "Pakai sekarang" sekarang ada di kelimanya: Aceh,
  中文, Русский, dan 日本語 mendapat bagian baru (Indonesia sudah punya,
  isinya disamakan), lengkap dengan perintah verifikasi, contoh CLI dan
  HTTP, daftar protokol kompatibel, tautan `docs/deploy.md` dan
  `docs/integrations.md`, serta catatan replay 2026-12-10. Paragraf
  pembacaan cermin 2026-12-10 juga masuk ke kelima terjemahan: `main` sama
  di GitHub, Codeberg, dan GitLab, semua push fast-forward, branch
  `gate3-replay-offline` bernilai `414da23` di keempat remote, dan hash
  harus dibaca ulang sebelum dikutip (`docs/mirrors.md`). Kalimat "belum
  ada API HTTP" di README Inggris dan terjemahannya dikoreksi: `POST
  /predict` sudah ada; yang belum ada adalah API keputusan yang divalidasi
  skema. Batas akurasi tugas sintetis (`runs/018-bayes-ceiling/`) dicatat
  juga di kelima terjemahan.
- Sepuluh perbaikan audit dokumentasi, tanpa angka atau status gate baru:
  path basi `data/golden-tokenizer.txt` dikoreksi menjadi
  `crates/jeumpa-ncm/data/golden-tokenizer.txt` di TODO dan CHANGELOG;
  shorthand `runs/004`, `runs/006`, `runs/001`, dan `runs/002` diganti
  nama direktori lengkap di CHANGELOG, `docs/ncm-stage-b.md`,
  `train/ncm_sweep.py`, dan `runs/013-ncm-latency/REPORT.md`; status Gate 3
  di ADR-0006 tidak lagi ditulis "sebagian"; klaim attention/Aceh dan
  cermin GitLab di README, TODO, dan `docs/mirrors.md` diperbarui dengan
  pembacaan 2026-12-09 dan sinkronisasi 2026-12-10 (`main` sama di tiga
  cermin, semua push fast-forward); checkbox cermin di TODO ditutup.
- Klaim status di README (en/id/aceh/zh/ja/ru), `docs/criteria.md`,
  `docs/architecture.md`, `docs/blueprint.md`, dan `docs/mirrors.md`
  diselaraskan dengan bukti yang ada: Fase 3 tercatat lulus dengan batas
  (parity 1e-5, replay lintas proses, p95 0,0136/0,0698 ms, peak RAM
  5.524/6.176 KB, replay offline), Fase 5 tercatat berjalan pada split dan
  anti-lookahead (`runs/015-phase5-split/`), `jeumpa-market` tidak lagi
  disebut kerangka kosong, dan Gate 5 menandai target/horizon serta split
  sebagai terukur. Tidak ada angka baru; Gate 3–5 tidak berubah status.
- Tiga angka README diselaraskan dengan `runs/` setelah audit: tabel
  batas `README.id.md` dan `README.ace.md` kini menyatakan latensi dan RAM
  sudah terukur di host lebih kecil (p95 0,0136/0,0698 ms, 5.524/6.176 KB)
  dan hanya perangkat acuan 8 GB yang belum, bukan "belum diukur";
  temperature menurunkan NLL WDBC di 8/10 seed (bukan 7/10) di keenam
  README, karena hanya seed 1338 dan 1341 yang naik; laju deteksi
  eksternal OOD ditulis sebagai angka gabungan 0,029 (rata-rata per seed
  0,031) dengan rentang per seed, bukan sebagai "rata-rata". Angka lain
  tidak berubah.
- `runs/010-replay-cross/` dijalankan ulang pada 2026-12-10 dengan kode
  sekarang (`JEJUMA_REPLAY_REQUIRE=1`, rustc 1.100.1 dan 1.88.0, wasmtime
  48.0.11, qemu-aarch64-static 7.2.0, zig 0.14.1). Keempat lingkungan
  berjalan tanpa `skip`, jadi klaim replay tidak lagi bergantung pada
  laporan 2026-12-06. Hasilnya sama: host dan 1.88.0 identik byte demi
  byte; wasm32-wasip1 dan aarch64 identik untuk tokenizer dan `drift`
  hanya pada digest probabilitas (aarch64 `coarse` tetap sama dengan
  host). `report.txt` baru hanya berbeda di baris jalur golden, yang kini
  menunjuk `runs/004-ncm-baseline/replay.txt`. `metrics.json` kedua target
  ditulis ulang; angka model tidak berubah, hanya `session`, `limits`, dan
  blok `latency` yang mengikuti harness terbaru.

### Added
- Uji sambungan dengan tiga agen nyata, dicatat di `docs/integrations.md`:
  opencode 1.19.6, NullClaw 2026.5.29, dan ZeroClaw 0.9.0 semuanya
  menjawab `malignant` lewat `jeumpa-serve`. Dari uji itu dua hal berubah:
  batas badan permintaan naik dari 64 KiB ke 1 MiB (ZeroClaw mengirim
  system prompt ~64 KB), dan pencarian fitur di rute chat sekarang
  memeriksa semua pesan dari yang terakhir ke yang pertama, bukan hanya
  pesan terakhir. Ada satu tes baru untuk system prompt 70 KB.
- Lapisan kompatibilitas protokol di `jeumpa-serve` (`src/compat.rs`):
  `POST /v1/chat/completions` dan `POST /v1/completions` (OpenAI, vLLM,
  llama.cpp), `GET /v1/models`, `POST /v1/messages` (Anthropic),
  `POST /api/chat`, `POST /api/generate`, `GET /api/tags` (Ollama), dan
  `GET /health`. Semua rute membaca satu baris JSON berisi 30 angka dari
  `prompt` atau isi pesan, lalu menjawab dengan nama kelas dari bundle;
  setiap balasan juga memuat objek `jeumpa` dengan probabilitas. `stream:
  true` didukung sebagai satu potongan (SSE untuk OpenAI, NDJSON untuk
  Ollama). Ada 12 tes di `tests/compat.rs`, termasuk satu tes yang
  memeriksa 57 baris fixture: `/predict`, `/v1/chat/completions`,
  `/v1/messages`, dan `/api/generate` memilih kelas yang sama dengan
  referensi onnxruntime di `runs/002-wdbc-baseline/python_reference.json`.
  Ditambah `Dockerfile` dan `docs/deploy.md` (host, Docker, systemd,
  contoh per protokol). Ini bukan model bahasa: tidak ada generasi teks
  bebas dan tidak ada panggilan LLM.
- Endpoint HTTP `POST /predict` di `jeumpa-serve` (`src/http.rs`), di atas
  `Bundle::predict`: satu baris JSON masuk, satu objek JSON keluar, sama
  dengan keluaran CLI. Server memakai `std::net` tanpa dependensi baru;
  `jeumpa-serve serve --bundle <dir> --addr <host:port>` menjalankannya.
  Kode balasan: 200, 400 (masukan buruk), 404, 405 (+`Allow: POST`), 411,
  413 (badan di atas 64 KiB). Ada 11 tes HTTP, termasuk satu yang bicara
  ke soket sungguhan di 127.0.0.1, dan satu tes CLI yang menjalankan
  `serve` lalu mengirim permintaan. Logika baris masukan dipindah ke
  `jeumpa_serve::predict_line` supaya CLI dan HTTP memakai jalur yang sama.
  Gate 6 tetap terbuka: keluaran belum divalidasi terhadap
  `schemas/decision.schema.json` dan server melayani satu koneksi pada
  satu waktu.
- CLI `jeumpa-serve predict`: memuat bundle v1 (`model.json` +
  `model.onnx`), menerapkan z-score dari bundle, menjalankan graph lewat
  `jeumpa-onnx` tanpa jaringan, lalu mencetak satu baris JSON berisi
  `probabilities`, `prediction`, dan `prediction_index`. Input lewat
  `--json` atau satu baris stdin; input salah keluar dengan kode 2.
  `jeumpa-serve` kini punya `src/lib.rs` (tipe `Bundle`, `Prediction`,
  `ServeError`), 10 tes integrasi di `tests/cli.rs`, dan `USABLE.md`.
  Satu tes membandingkan baris fixture dengan referensi onnxruntime
  (`runs/002-wdbc-baseline/python_reference.json`, selisih < 2e-4). Gate 6
  tetap terbuka: keluaran belum divalidasi terhadap
  `schemas/decision.schema.json` dan API HTTP belum ada. README en/id dan
  baris roadmap di empat terjemahan lain diperbarui dari "belum ada CLI".
- `crates/jeumpa-ncm/examples/tokenization_probe.rs` dan
  `scripts/tokenization-probe.sh`: probe informasi kelas setelah
  tokenisasi, bukti `runs/017-tokenization-probe/`. Softmax regression
  yang sama dilatih pada fitur asli dan pada fitur hasil rekonstruksi
  codebook (10 seed, 9 sel ukuran). Hasil: akurasi 0,9509 versus 0,9649
  pada 3 level × 32 entri (bertahan 98,5 %, selisih di bawah SD
  antar-seed 0,03), tetapi NLL 0,201 versus 0,119 dan Brier 0,083 versus
  0,056, memburuk di semua 9 sel. Lantai kelas mayoritas 0,633. Jadi
  tokenizer mempertahankan pemisahan kelas dan merusak kualitas
  probabilitas; hasil tahap B tetap negatif dan Gate 4 tetap `[ ]`.
- Sapu ukuran codebook `train/codebook_sweep.py` dan
  `scripts/codebook-sweep.sh`: 1/2/3 level x 8/16/32 entri pada WDBC,
  10 seed, bukti `runs/016-codebook-size-sweep/`. Semua 12 langkah
  menurunkan MSE final test di 10/10 seed, jadi manfaat belum berhenti di
  dalam grid, tetapi imbalan per parameter turun sekitar 23 kali dari
  langkah terbaik (E8 level 1→2: -3,59 MSE per 240 parameter) ke langkah
  terburuk (L3 E16→E32: -0,93 MSE per 1.440 parameter). L3-E8 (720
  parameter, MSE 7,65) mengalahkan L1-E32 (960 parameter, MSE 10,66), dan
  jarak train-test membesar dari 0,80 ke 3,32. Skrip mengimpor
  `train/codebook.py` sehingga tidak ada implementasi kedua; prefiks
  level dibuktikan sama dengan pelatihan k level pada seed 1337. Tidak
  ada klaim model dan Gate 4 tetap `[ ]`.
- Bagian "Use it now" di `README.md` dan "Pakai sekarang" di
  `docs/i18n/README.id.md`: lima perintah yang sudah berjalan hari ini
  (`cargo test --all`, `./scripts/verify.sh`, dua contoh yang
  mereproduksi run, dan `./scripts/gate3.sh`), ditambah batas bahwa CLI
  dan API belum ada. Pada 2026-12-10 kedua contoh dijalankan ulang dan
  `runs/000-baseline/metrics.json` serta
  `runs/002-wdbc-baseline/metrics.json` keluar tanpa selisih. Empat
  README terjemahan lain belum memuat bagian ini.
- `jeumpa-market` sekarang berisi fondasi Fase 5 (ADR-0007): parser bar
  OHLCV, split kronologis per tahun (2012–2018 / 2019 / 2020 / 2021 /
  2022+), embargo satu hari, aturan celah 5 menit, fitur lag return yang
  hanya membaca bar ≤ `t`, dan kuantil kelas dari train. Bukti
  `runs/015-phase5-split/`: 6.540.184 bar setelah pembersihan (SHA256
  cocok dengan pin), enam uji anti-lookahead lulus termasuk fitur yang
  tidak berubah ketika seluruh close setelah `t` dikali 3, dan ambang
  kuantil per horizon. 12 tes unit menutup bug purge dan batas celah yang
  tertangkap sebelum run. Belum ada model, baseline, atau biaya backtest,
  jadi Gate 5 tetap `[ ]`.
- `train/seed_sweep.py` kini menulis blok `paired_logistic_vs_mlp` ke
  `runs/004-seed-sweep/summary.json`: selisih per seed antara logistic
  regression dan MLP pada split test yang sama, dengan CI 95 %
  percentile bootstrap berpasangan (10.000 resampel atas 10 seed). Hasil:
  NLL −0,1007 (−0,1459 sampai −0,0589) sintetis dan −0,0657 (−0,1041
  sampai −0,0282) WDBC, jadi logistic lebih baik di kedua tugas; accuracy
  +0,0342 (0,0150–0,0517) sintetis dan 0,0000 (−0,0070 sampai 0,0070)
  WDBC, jadi klaim accuracy hanya sah di sintetis. Klaim pemilihan model
  di README, TODO, dan `USABLE.md` kini memakai selisih berpasangan ini.
- `crates/jeumpa-decide/examples/repeated_kfold.rs` dan
  `train/repeated_kfold.py`: varians prosedur split berulang 5 lipatan ×
  5 pengulangan pada dataset tetap, memakai protokol lima peran yang sama
  (test dipisahkan dulu, sisa 0,9 dibagi 0,5/0,15/0,15/0,1). Agregasi
  menghitung SD lipatan, SD antar-pengulangan, dan interval Nadeau–Bengio
  terkoreksi, lalu membandingkannya dengan bootstrap 10 seed. Bukti
  `runs/014-repeated-kfold/`: bootstrap lebih sempit 2,1–2,5× untuk ECE
  dan coverage, 1,4–1,6× untuk NLL, dan hampir sama untuk accuracy —
  klaim interval ECE/coverage di README kini menyebut koreksi ini.
- Harness tahap B kini mengukur latensi dengan bentuk Gate 3: p50/p95
  untuk batch penuh dan satu baris, plus baseline Gate 1
  (`SoftmaxRegression` pada fitur mentah) di harness yang sama dengan
  `black_box`. Bukti `runs/013-ncm-latency/` (seed 1337, kedua tugas)
  mencatat metrik identik dengan `runs/004-ncm-baseline` dan NCM routed 0,94/8,92 µs
  per baris versus 0,047/0,078 µs untuk baseline logistic — 20× dan 114×
  lebih lambat di p50. Early exit tidak membuat NCM lebih murah daripada
  baseline; kesimpulan berhenti di `runs/004-ncm-baseline` tidak berubah.
- `jeumpa-ncm::codec`: format kanonik `jeumpa-residual-codebook` v1 untuk
  menyimpan codebook tokenizer tanpa dependensi baru — `ResidualVq::to_text`
  dan `from_text`. Nilai disimpan sebagai bit `f32` heksadesimal sehingga
  muat ulang tidak membulatkan ulang, dan checksum FNV-1a 64 menolak berkas
  yang berubah, terpotong, atau beda versi. `train/codebook.py` menulis
  `codebook.vq` + `train_codes.txt`, `examples/codebook_reload.rs` memuatnya
  kembali dan mem-encode ulang baris train. Di 10 seed teks yang ditulis
  ulang byte-identik dan semua kode train sama (`serialization.json`,
  `parity.json`). Spesifikasi: `docs/codebook-format.md`; bukti:
  `runs/012-codebook-reconstruction/`.
- `train/codebook.py`, `scripts/codebook.sh`, dan
  `runs/012-codebook-reconstruction/`: pipeline residual k-means tahap B di
  `train/` yang menulis artetak `codebook.json` (dataset + hash, split,
  z-score train, konfigurasi, codebook, digest) dan mengukur kualitas
  rekonstruksinya pada final test WDBC. Hasil 10 seed: MSE 6,21 ± 1,15
  (R² 0,777) versus 27,31 untuk codebook acak, dengan jarak overfit
  train 3,66. `crates/jeumpa-ncm/examples/codebook_parity.rs` membuktikan
  codebook Python bit-identik dengan `jeumpa_ncm::train_codebooks`
  (`parity.json`, `"identical": true`). Status Gate 4 tidak berubah.
- `jeumpa-ncm::predictor`: NCM-2 tahap B ADR-0006 — `train_codebooks`
  (k-means residual deterministik pada train split), `LinearHead`,
  `MlpHead` (16 unit `tanh`), dan `NcmPredictor` dengan aturan early exit
  `max p_coarse ≥ τ` dan margin `p(1) − p(2) ≥ m`. `select_exit` memilih
  τ/m pada validation (exit rate tertinggi dengan selective risk coarse ≤
  risiko baseline; bila tidak ada, aturan dibuat mustahil dan exit rate 0
  dilaporkan). Tes unit mengunci determinisme fitting, grid τ/m, dan
  penolakan data train yang cacat. Parameter gabungan 530 (sintetis) dan
  3.472 (WDBC).
- `crates/jeumpa-ncm/examples/ncm_baseline.rs`, `scripts/ncm-sweep.sh`, dan
  `train/ncm_sweep.py`: harness 10 seed sintetis + WDBC yang menulis
  `runs/009-ncm-baseline/`, termasuk replay dua proses (`--replay`,
  `replay.txt`) dan agregat dengan interval bootstrap. Hasilnya
  **negatif**: NLL gabungan 0,7507/0,2277 versus logistic 0,6709/0,1189,
  Brier lebih buruk > 1 stderr, selective risk 0,2433/0,0382 versus
  0,2069/0,0202. Gate 4 tidak lulus dan NCM tidak dipromosikan; alasannya
  dicatat di `runs/009-ncm-baseline/REPORT.md` dan `docs/ncm-stage-b.md`.
- `scripts/replay-cross.sh` dan `runs/010-replay-cross/`: replay NCM
  diperluas ke luar satu mesin. rustc 1.88.0 dan 1.100.1 menghasilkan
  tokenizer dan digest predictor identik byte demi byte pada target yang
  sama; `wasm32-wasip1` di wasmtime dan biner native
  `aarch64-unknown-linux-gnu` di qemu-user menghasilkan tokenizer identik
  tetapi digest probabilitas predictor bergeser karena `exp`/`ln`/`tanh`
  memakai libm target. Pada aarch64 hanya fine path (`tanh`) yang
  bergeser; `coarse` dan digest dataset identik. Medan keputusan tetap
  sama pada seed 1337. `tests/evidence.rs` mengunci cakupan bukti (host,
  toolchain lain, target bytecode, ISA ARM).
- `scripts/replay-drift.sh`, `train/ncm_drift.py`, dan
  `runs/011-replay-drift/`: geseran lintas lingkungan diukur pada 10 seed
  sintetis. Semua medan keputusan identik di 10/10 seed untuk aarch64 dan
  wasm32; hanya besaran probabilitas/kalibrasi bergeser, maksimum 3,78e-4
  (temperature) dan ≤1,7e-5 pada NLL/Brier agregat.
- `docs/adr/0008-libm-deterministik.md`: usulan mengganti `exp`/`ln`/`tanh`
  jalur keputusan dengan `libm` Rust murni yang dipin (MIT OR Apache-2.0)
  agar replay lintas arsitektur bisa diklaim bit-exact. Belum diterapkan;
  konsekuensinya semua angka `runs/` harus diregenerasi.
- MSRV dikunci di `1.88` (`rust-version` workspace dan semua crate).
  rustc 1.85.0 gagal build karena `slice::as_chunks` masih unstable;
  `scripts/verify.sh` memeriksa build dengan 1.88.0 bila terpasang.
- `crates/jeumpa-ncm/src/bin/tokenizer_evidence.rs` dan
  `runs/008-ncm-tokenizer/`: bukti terukur tahap A pada 1.024 vektor dengan
  codebook acak ber-seed tetap — mean MSE 2,116/1,700/1,554 untuk 1/2/4
  level, semua 16 entri terpakai di tiap level, 0,283 ms per 1.024 vektor
  (release), plus `tests/evidence.rs` yang membandingkan dua proses dengan
  berkas bukti yang di-commit.
- `train/laya_compare.py` + `train/requirements-laya.txt`: harness
  pembanding Laya tahap C ADR-0006. Paket dipin (`laya` 0.5.12,
  Apache-2.0, torch CPU, transformers, huggingface_hub), checkpoint
  `convaiinnovations/laya` 421M dicatat menurut model card, bobot tidak
  disimpan di repo, dan tidak ada crate yang bergantung padanya. Dua
  render teks dari fixture Gate 1 diukur; hasilnya Laya mengembalikan
  satu kelas untuk semua 57 baris (akurasi 0,4035 = mayoritas) dengan
  Brier/NLL lebih buruk dari baseline, dicatat sebagai kolaps di
  `runs/007-laya-comparison/` beserta peringatan checkpoint tentang
  temperature yang tidak sah.
- `jeumpa-ncm`: tokenizer residual-VQ tahap A ADR-0006 — `ResidualVq`
  dengan satu codebook per level, `encode`/`decode`/`quantize`, dan
  `VqError` yang menyebut level/entri/indeks. Deterministik tanpa RNG:
  pencarian urut indeks dan jarak kembar dimenangkan indeks terkecil.
  Input non-finite, bentuk codebook yang rusak, jumlah kode salah, dan
  kode di luar jangkauan ditolak. 10 tes unit + 1 doctest; belum ada
  klaim metrik dan codebook belum dilatih. Kode stabil antar-jalan
  dibuktikan, bukan diasumsikan:
  `crates/jeumpa-ncm/data/golden-tokenizer.txt` menyimpan
  codebook dan kode harapan yang ditulis tangan, bin `ncm_codes`
  mencetak kode untuk fixture itu, dan `tests/stability.rs`
  menjalankannya tiga kali sebagai proses anak lalu membandingkan
  keluarannya dengan fixture (3 tes integrasi, termasuk encode ulang
  dari hasil decode).
- `train/validate_bundle.py`: memvalidasi `model.json` terhadap
  `schemas/model-bundle.schema.json` dan dipanggil oleh
  `train/export_onnx.py` serta `scripts/parity.sh`. Field tak dikenal,
  tipe salah, dan field wajib yang hilang ditolak; `--self-test`
  membuktikannya, sehingga kontrak ditegakkan alih-alih diasumsikan.
  Dependensi Python baru: `jsonschema` 4.25.1 (MIT), Rust tetap tanpa
  dependensi.
- `crates/jeumpa-onnx/examples/gate3.rs` dan `scripts/gate3.sh`: replay
  lintas proses (dua PID, hash `model.json`/`model.onnx`/config/fixture,
  digest output bit-exact), benchmark latency p50/p95, peak RAM dari
  `VmHWM` dengan fallback `VmRSS`, dan replay offline di dalam
  `unshare -rn`. Bukti: `runs/006-replay-latency-offline/`; linear dan
  MLP masing-masing 0,0136 ms dan 0,0698 ms p95 (batch 57 baris),
  5.524/6.176 KB peak RAM, dan output offline identik dengan online.
  Gate 3 lulus dengan batas host (2 vCPU/4 GiB, bukan perangkat acuan
  8 GB). Peak RAM yang tidak terukur (0 KB) kini menggagalkan gate,
  bukan dianggap lulus.
- `gate3.rs` mencatat `peak_rss_source` per kasus dan memakai `VmRSS`
  bila kernel tidak mengekspos `VmHWM`, sehingga host tanpa `VmHWM`
  tidak lagi melaporkan 0 KB sebagai bukti.
- Kontrak artefak v1 menerima keluarga `mlp`: `model.hidden_activation`
  (`relu`/`tanh`), `model.selected_for_gate2`, dan `weights.layers`
  berisi `{values, bias}` per layer (ADR-0004, revisi 2026-12-04). Bundle
  `runs/005-wdbc-mlp/` menyimpan MLP WDBC 30→16→2 (530 parameter) dengan
  temperature yang difit pada logits MLP sendiri.
- `jeumpa-onnx` mengeksekusi `Relu` dan `Tanh` element-wise, sehingga
  graph dengan satu layer hidden tidak lagi ditolak; `parity.sh` kini
  mengekspor dan memeriksa dua kasus (linear dan MLP) pada fixture yang
  sama. Hasil MLP: selisih maksimum 2,05e-12, argmax identik 57/57,
  `runs/005-wdbc-mlp/parity.json`.
- `jeumpa-decide::decision`: kepala keputusan tanpa dependensi yang
  mengeluarkan JSON sesuai `schemas/decision.schema.json` — prediction,
  uncertainty (`calibrated`, `calibration_method`, `prediction_set`,
  `nominal_coverage`, `unbound`, `abstain`, `reason_codes`), decision, dan
  metadata (model, `config_hash`, schema version, `levels_used`, `ms`).
  Kebijakan abstain sama dengan Gate 2 (set kosong menang atas low
  confidence) dan `decision.choice` selalu `null` saat abstain; head
  menolak kelas duplikat/kosong, jumlah probabilitas yang tidak cocok,
  label set di luar rentang, serta ambang/coverage tidak valid. Tes
  integrasi memvalidasi keluaran terhadap berkas schema dengan kontrol
  negatif.
- Policy abstain Gate 2 menggabungkan ambang `max_prob` dengan prediction
  set conformal: set kosong selalu abstain, alasannya dihitung terpisah
  (`abstained_empty_set`, `abstained_low_confidence`), dan hasil policy
  `max_prob` saja tetap dilaporkan sebagai pembanding. WDBC: 6/57 abstain
  dengan selective risk 0 pada 51 yang dijawab; sintetis tidak berubah
  (0 set kosong).
- Reliability bins (15 bin dengan count, mean confidence, dan accuracy,
  sebelum dan sesudah kalibrasi) ditulis ulang ke kedua `metrics.json`;
  jumlah count diverifikasi sama dengan jumlah sampel test. Metrik
  conformal sintetis kini mencatat `empty_sets` dan `singleton_sets`.
- Kontrak artefak model v1 (`docs/model-artifact.md`) dengan schema
  `schemas/model-bundle.schema.json` dan ADR-0004: bundle `model.json`
  (bobot, preprocessing, kalibrasi, deklarasi graph) + `model.onnx`
  (opset 17, IR 8).
- `crates/jeumpa-onnx`: pembaca protobuf ONNX dan JSON minimal tanpa
  dependensi, serta eksekutor terbatas untuk `MatMul`, `Add`, `Div`,
  `Softmax`, dan `Identity`; operator lain ditolak dengan error bernama.
- `train/export_onnx.py` dan `train/requirements.txt`: ekspor bundle ke
  ONNX, validasi `onnx.checker`, dan referensi ONNX Runtime + NumPy.
- `scripts/parity.sh` dan `runs/003-onnx-parity/`: parity Python↔Rust
  pada 57 baris test WDBC, 114 nilai probabilitas, selisih maksimum
  1,19e-7 (toleransi 1e-5), argmax identik 57/57.
- `wdbc_baseline.rs` menulis `runs/002-wdbc-baseline/model.json` dan
  mengembalikan statistik standardisasi train; `metrics.json` Gate 1/2
  tetap byte-identik dengan commit sebelumnya.
- `jeumpa-decide::ood`: ambang pada target false-positive rate,
  `DetectionReport` (TP/FN/FP/TN beserta rate), skor `1 - max_prob` dan
  RMS fitur terstandardisasi, dengan tes.
- Reliability bins disimpan ke `metrics.json` untuk kedua run, sebelum
  dan sesudah kalibrasi.
- Pengukuran OOD/unbound pada WDBC: dua detektor, set OOD eksternal
  nyata (WDBC Prognostic, UCI ID 16, CC BY 4.0) di
  `data/wdbc-prognostic/` dengan `PROVENANCE.md`, false-positive pada
  test, dan false-negative pada 42 kasus eksternal yang tidak mengulang
  vektor fitur WDBC.
- Dataset nyata pertama: WDBC (UCI ID 17, CC BY 4.0) di `data/wdbc/`
  dengan `PROVENANCE.md` (URL, tanggal, hash arsip dan CSV, lisensi,
atribusi, definisi label) dan entri `configs/datasets.yaml`.
- `crates/jeumpa-decide/examples/wdbc_baseline.rs`: pipeline Fase 1 pada
  data nyata dengan split lima arah tercatat, standardisasi dari train
  saja, dan uji sensitivitas conformal.
- Bukti `runs/002-wdbc-baseline/metrics.json` dan `REPORT.md`, termasuk
  perbandingan langsung dengan baseline sintetis.
- `jeumpa-core`: matriks dense, RNG deterministik, SHA-256 tanpa
  dependensi, layer dense, dan MLP dengan backprop manual serta tes
  gradien.
- `jeumpa-decide`: distribusi probabilitas tervalidasi, Brier, NLL,
  accuracy, confusion matrix, manifest split lima arah, softmax
  regression, temperature scaling, ECE dengan bin, split conformal, dan
  evaluasi abstain/selective risk.
- Bukti Gate 0 dan Gate 1: `runs/000-baseline/metrics.json`,
  `runs/001-probability-baseline/metrics.json`, `REPORT.md` keduanya,
  `USABLE.md` untuk kedua crate, dan `configs/prob_baseline.yaml`.

### Fixed
- `ResidualVq::encode` menerima input finite yang jarak kuadratnya meluap
  menjadi tak hingga. Di build debug itu memicu `debug_assert`, di build
  release semua entri tampak sama jauh sehingga indeks 0 dipilih — dua
  hasil berbeda untuk input yang sama. Luapan kini menjadi
  `VqError::DistanceOverflow` (level, entri) di kedua profil, dan
  penjumlahan vektor saat decode yang meluap menjadi
  `ReconstructionOverflow`, bukan tak hingga yang dikembalikan sebagai
  rekonstruksi.
- `runs/008-ncm-tokenizer/metrics.json` menamai digest FNV-1a 64 sebagai
  `codebook_sha256`. Field-nya kini `codebook_digest` dengan awalan
  `fnv1a64:`; angkanya tidak berubah, hanya namanya yang tidak lagi
  mengklaim SHA-256.
- Tes tahap A bernama `more_levels_never_increase_error` dan `USABLE.md`
  menjanjikan error rekonstruksi tidak pernah naik saat level ditambah.
  Untuk residual-VQ serakah itu tidak benar: bila level baru tidak punya
  pusat dekat residu nol, rekonstruksi bisa menjauh. Nama tes diperbaiki
  dan kontraexample 1D ditambahkan; kode tokenizer tidak berubah.

### Changed
- Tahap B ADR-0006 diukur ulang pada path yang ditetapkan rancangan §7,
  `runs/004-ncm-baseline/`, memakai harness beku yang sama; angka per seed
  identik dengan `runs/009-ncm-baseline/` selain latensi dan metadata sesi,
  dan run pertama itu dibiarkan utuh. Rujukan bukti NCM di README, TODO,
  `docs/criteria.md`, `docs/architecture.md`, dan `USABLE.md` crate kini
  menunjuk path 004.
- Dokumentasi diselaraskan dengan isi repository: klaim attention dan
  modul Bahasa Aceh di ADR-0005 dikoreksi dengan catatan bertanggal
  (keputusan tidak berubah), kalimat rencana attention di
  `docs/blueprint.md` tidak lagi menyatakan komponen itu sudah ada,
  status crate di `docs/architecture.md`
  diperbarui (`jeumpa-onnx` dan `jeumpa-ncm` terisi, predictor
  coarse-to-fine ada), nama direktori `runs/` di ADR-0008 ditulis lengkap,
  dan checkbox tahap B di TODO ditutup sesuai bukti.
- `train/seed_sweep.py` kini juga menulis blok `confidence_intervals`
  (percentile bootstrap 10.000 resampel atas 10 seed, dengan seed/split
  sebagai unit resampling, PRNG seed tetap sehingga replayable; plus
  Wilson per seed untuk accuracy dan coverage) ke `summary.json`, dan
  `runs/004-seed-sweep/REPORT.md` mendapat bagian "Interval kepercayaan
  95 %". Angka 10 seed yang dikutip sekarang berpasangan dengan
  intervalnya: sintetis accuracy 0,718 (0,685–0,751), NLL 0,671
  (0,624–0,717), ECE 0,103 (0,093–0,113), coverage 0,897
  (0,876–0,916); WDBC accuracy 0,967 (0,951–0,981), NLL 0,146
  (0,088–0,206), ECE 0,039 (0,029–0,048), coverage 0,916
  (0,883–0,942). Interval ini hanya meresampel 10 split yang dijalankan;
  varians rasio split tetap belum diukur. README utama, lima README
  terjemahan, dan `crates/jeumpa-decide/USABLE.md` diselaraskan dengan
  angka yang sama, termasuk sel ECE yang kini memakai rata-rata 10 seed
  (0,103/0,039) dan menyebut angka seed 1337 sebagai satu sampel.
- `train/seed_sweep.py` kini menulis `variance`, `std`, dan `stderr`
  (populasi 10 seed) per metrik ke `summary.json`, dan
  `runs/004-seed-sweep/REPORT.md` punya bagian "Varians antar-seed".
  Akurasi SD 0,0537 (sintetis) / 0,0254 (WDBC), NLL 0,0758 / 0,0965,
  ECE 0,0165 / 0,0156, coverage 0,0321 / 0,0495. Perubahan ECE akibat
  kalibrasi (+0,0041 dan +0,0022) lebih kecil dari SD-nya, jadi arahnya
  tidak bisa disimpulkan dari angka tunggal.
- Set unbound sintetis (`shift_plus_3sd`, `permuted_columns`) diganti
  dengan data OOD nyata: WDBC Prognostic. Dari 198 baris, 156 mengulang
  vektor fitur WDBC dan dibuang saat evaluasi, menyisakan 42 kasus. Pada
  split test seed 1337, FPR tetap 6/57 (`1 - max_prob`) dan 4/57 (RMS
  fitur), tetapi deteksi kasus eksternal hanya 2/42 dan 6/42 (FNR 0,952
  dan 0,857) — kedua detektor hampir buta pada pergeseran nyata. Rata-rata
  10 seed: detection rate 0,029 dan 0,143.
- Gate 1/2 tidak lagi bersandar pada satu split: `scripts/seed-sweep.sh`
  menjalankan ulang pipeline Fase 1 pada 10 seed untuk sintetis dan WDBC,
  `train/seed_sweep.py` meringkas rata-rata/min/maks ke
  `runs/004-seed-sweep/summary.json`, dan `runs/004-seed-sweep/REPORT.md`
  melaporkan rentangnya. Kedua contoh baseline kini menerima seed dan
  direktori keluaran lewat argumen; tanpa argumen hasilnya byte-identik
  dengan artefak run 001/002.
- Dua klaim dikoreksi oleh sweep: (1) validasi WDBC memilih logistic
  6/10 dan MLP 4/10 dengan akurasi rata-rata sama 0,9649 — yang stabil
  hanya NLL (logistic 0,1189 vs MLP 0,1846); (2) temperature scaling
  menurunkan NLL di 7–8 dari 10 seed tetapi rata-rata ECE naik di kedua
  tugas (sintetis 0,0986 → 0,1026; WDBC 0,0365 → 0,0386), jadi
  penurunan ECE di run 002 adalah efek satu split.
- Status dokumentasi diselaraskan dengan isi repository: klaim angka XOR
  lama diganti hasil terukur, dan klaim bahwa attention serta crate
  `jeumpa-aceh` sudah ada dihapus karena tidak ada di snapshot ini.
- Temperature scaling dilaporkan sebagai hasil campuran: NLL dan Brier
  turun, ECE naik tipis pada 120 sampel test.
- Arah utama Jeumpa ditetapkan probability-first melalui ADR-0005.
- Plafon 40M diperjelas sebagai jumlah gabungan parameter neural yang
  aktif bersama pada satu konfigurasi inference.
- Roadmap diubah agar probabilistic baseline, calibration, conformal,
  dan abstain mendahului NCM/Transformer/Kronos.
- Dokumentasi API dan JSON Schema diarahkan ke output probabilistik
  terstruktur; belum mengklaim endpoint terimplementasi.
- Data protocol memisahkan train, validation, probability calibration,
  conformal calibration, dan final test.
- README dan ringkasan bahasa diselaraskan dengan status repository
  yang sebenarnya.
- Fase 1 kini punya bukti pada dataset nyata, bukan hanya sintetis;
  logistic regression kembali mengalahkan MLP, dan 6 prediction set
  kosong pada WDBC dicatat sebagai celah Gate 2.
- `scripts/sync-remotes.sh` tidak lagi memakai ulang `origin` untuk
  GitLab, tidak pernah memakai `--force`, dan menolak push bila mirror
  memiliki commit yang tidak ada di HEAD; tersedia mode `--check` dan
  `--dry-run`. `docs/mirrors.md` mencatat keadaan ref yang benar-benar
  terbaca pada 2026-12-03.

### Preserved
- ADR-0001: nama Jeumpa dan prinsip.
- ADR-0002: Rust core, Python training-only, ONNX.
- ADR-0003: GPU T4×2 sebagai opsi training Kaggle.
- Keputusan modul Bahasa Aceh offline dan gateway yang tidak diserap;
  berkas ADR-0004 sendiri tidak ada di snapshot ini, begitu pula
  implementasi attention dan crate `jeumpa-aceh`.

## [0.0.1] — 2026-11-28
### Added
- Kerangka awal repository dan dokumentasi proyek.
