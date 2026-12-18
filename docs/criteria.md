# Criteria — syarat gate

Setiap gate wajib memenuhi lima hal: tes hijau, metrik tercatat di
`runs/<session>/metrics.json`, `USABLE.md`, hasil dijelaskan kepada
pemilik, dan commit menyertakan bukti/metrik. Hasil negatif yang terukur
tetap sah; klaim tanpa angka tidak.

## Gate 0 · Fondasi — PASSED
- [x] `cargo test` dan tes numerik fondasi lulus pada baseline yang dicatat.
- [x] Matmul cocok dengan referensi NumPy dalam toleransi yang dicatat
  (`runs/000-baseline/numpy_parity.json`, toleransi 1e-5, selisih
  maksimum 5,67e-8, NumPy 2.5.5).
- [x] XOR 4/4 benar.
- [x] `runs/000-baseline/metrics.json` tersedia.
- [x] `crates/jeumpa-core/USABLE.md` tersedia.

## Gate 1 · Probabilistic baseline — PASSED pada tugas sintetis dan pada data nyata WDBC
- [x] Prior/majority baseline dan logistic regression baseline tersedia.
- [x] Small MLP dibandingkan dengan baseline sederhana.
- [x] Distribusi klasifikasi finite, non-negative, dan jumlah probabilitas = 1
  dalam toleransi numerik.
- [x] Brier Score, NLL, accuracy, confusion matrix, sample count tercatat.
- [x] Train/validation/calibration/conformal-calibration/test dipisahkan.
- [x] Seed, data revision/hash, label definition, dan config hash tercatat.
- [x] Tidak ada final-test tuning.
- [x] `USABLE.md` dan metrics lengkap.

Bukti: `runs/001-probability-baseline/metrics.json` dan `REPORT.md`
(tugas sintetis), serta `runs/002-wdbc-baseline/metrics.json` dan
`REPORT.md` (WDBC, UCI ID 17, CC BY 4.0, label dan split tercatat).
Satu seed per tugas. Tidak ada klaim di luar kedua dataset itu; test
WDBC hanya 57 sampel dan datasetnya benchmark diagnostik publik.

## Gate 2 · Calibration dan uncertainty — PASSED dengan batas
- [x] ECE < 0.15 pada evaluasi yang ditetapkan; jumlah bin, strategi binning,
  dan jumlah sampel dilaporkan. Hasil: 0,0184 (WDBC) dan 0,1009 (sintetis),
  15 bin equal-width, 57 dan 120 sampel test.
- [x] Brier dan NLL sebelum/sesudah calibration dilaporkan.
- [x] Per-bin counts dan statistik bin tersimpan di `metrics.json`
  (reliability diagram sebagai gambar belum dibuat).
- [x] Conformal nominal coverage ditetapkan sebelum test (0,90).
- [x] Empirical coverage dan average prediction-set size dilaporkan,
  termasuk jumlah set kosong.
- [x] Asumsi exchangeability dan keterbatasan distribution shift dinyatakan.
- [x] Abstention rate dan selective risk dilaporkan; tidak dipaksa ke
  rentang 5–40%. Hasil WDBC: 6/57 abstain (0,1053) dengan selective risk
  0 pada 51 yang dijawab; sintetis: 0,3417 dengan selective risk 0,2278.
- [x] Policy abstain memperlakukan prediction set kosong sebagai abstain,
  menghitung alasan secara terpisah (`abstained_empty_set`,
  `abstained_low_confidence`), dan tetap melaporkan hasil policy
  `max_prob` saja sebagai pembanding di `metrics.json`.
- [x] OOD/unbound false-positive dan false-negative dilaporkan untuk dua
  detektor pada kohort eksternal nyata. Ambang ditetapkan pada split
  validation dengan target FPR 0,05. Pada test WDBC: FPR 0,105 (6/57)
  untuk `1 - max_prob` dan 0,070 (4/57) untuk RMS fitur terstandardisasi.
  Pada 42 kasus WDBC Prognostic yang vektor 30 fiturnya tidak muncul di
  WDBC: FNR 0,952 (40/42) dan 0,857 (36/42). **Batas:** kohort eksternal
  memakai 30 fitur inti yang sama (kohort dan endpoint berbeda,
  modalitasnya sama), dan kedua detektor masih melewatkan lebih dari 85%
  kasus. Ini bukti pengukuran pada data nyata, bukan bukti kemampuan OOD
  yang memadai; peningkatan detektor tetap tugas terbuka di `TODO.md`.

Bukti: `runs/002-wdbc-baseline/metrics.json` bagian `reliability` dan
`ood`, `runs/004-seed-sweep/REPORT.md` untuk 10 seed, serta
`runs/001-probability-baseline/metrics.json` bagian `reliability`. Data
OOD: WDBC Prognostic (UCI ID 16, CC BY 4.0), tercatat di
`configs/datasets.yaml` dan `data/wdbc-prognostic/PROVENANCE.md` dengan
hash `a9e6c6bf…28e01`. Tidak ada lagi set unbound sintetis; angka di atas
direproduksi ulang dengan
`cargo run --release -p jeumpa-decide --example wdbc_baseline` tanpa
perubahan pada `runs/`.

## Gate 3 · Rust inference — PASSED dengan batas
- [x] Kontrak artefak model v1 tercatat dan dapat diperiksa
  (`docs/model-artifact.md`, `schemas/model-bundle.schema.json`, ADR-0004),
  mencakup dua keluarga: `softmax_regression` dan `mlp`.
- [x] ONNX model berhasil dimuat dan dijalankan di Rust melalui
  `jeumpa-onnx` (subset `MatMul`/`Add`/`Div`/`Relu`/`Tanh`/`Softmax`,
  bukan runtime ONNX umum), untuk graph linear maupun MLP.
- [x] Python/Rust parity lulus toleransi numerik yang ditetapkan (1e-5)
  pada baris fixture yang sama: linear selisih maksimum 1,19e-7 dan MLP
  2,05e-12 pada 114 nilai, argmax identik 57/57 keduanya, hasil eksekusi
  ulang identik.
- [x] Replay untuk fixture identik lulus lintas proses dengan hash
  model/config/input: dua proses berbeda (PID 2616 vs 2617 dan 2619 vs
  2620) menghasilkan digest output yang sama persis untuk linear maupun
  MLP; hash `model.json`, `model.onnx`, config, dan fixture dicatat.
- [x] Peak RAM <1,5 GB dan jalur cepat <500 ms terukur di host ini:
  p95 batch 57 baris 0,0136 ms (linear) dan 0,0698 ms (MLP); p95 satu
  baris 0,00166 ms dan 0,00311 ms; peak RAM 5.524 KB dan 6.176 KB dari
  `VmRSS` karena host pengukuran tidak mengekspos `VmHWM`. Harness gagal
  bila pembacaan RAM nol atau tidak tersedia, jadi angka yang hilang
  tidak pernah dilaporkan sebagai lulus.
- [x] Uji offline: replay dijalankan di dalam `unshare -rn` (network
  namespace tanpa route), setelah probe TCP keluar gagal
  (`Network is unreachable`), dan outputnya identik dengan run online.
- [x] Total parameter neural yang aktif ≤40M: model linear 62 parameter
  dan MLP 530 parameter, dicatat di `parity.json`. **Definisi "aktif":**
  seluruh parameter neural yang dimuat untuk satu konfigurasi inference —
  encoder, predictor, dan learned head — bukan hanya subset yang dieksekusi
  pada satu request; routing dan early exit tidak boleh dipakai untuk
  menghitung subset itu (definisi yang sama di `AGENTS.md` §2 dan
  `docs/architecture.md`). Ini belum menjadi uji untuk model besar.


Bukti: `runs/002-wdbc-baseline/model.json` dan `model.onnx`,
`runs/003-onnx-parity/parity.json` (linear), `runs/005-wdbc-mlp/model.json`
dan `parity.json` (MLP), serta `runs/006-replay-latency-offline/`
(replay, latency, peak RAM, offline). **Batas:** latency dan RAM diukur
pada host 2 vCPU / 4 GiB, bukan perangkat acuan 8 GB, dan hanya untuk
graph 62 dan 530 parameter; replay hanya diuji pada mesin dan binary yang
sama, belum lintas arsitektur.

## Gate 4 · Hierarchical/NCM — opsional

Diukur 2026-12-05 (arsip `runs/009-ncm-baseline/`) dan diulang 2026-12-06 di
`runs/004-ncm-baseline/` (kanonik) dengan angka per seed identik: baseline ada, parameter 530/
3.472, metrik dibandingkan pada 10 seed di dua tugas, tetapi NLL dan Brier
lebih buruk di luar satu stderr dan selective risk lebih buruk, sehingga
tidak ada manfaat yang terukur. Semua kotak di bawah tetap terbuka; NCM
berhenti sampai ada rancangan baru.

- [ ] Ada baseline lulus sebagai pembanding.
- [ ] Total parameter gabungan ≤40M (definisi "aktif" di Gate 3).
- [ ] Metrik probabilitas dan latency dibandingkan pada data held-out.
- [ ] Early exit tidak merusak coverage/calibration di luar toleransi.
- [ ] Kompleksitas hanya dipertahankan bila manfaatnya terukur.

## Gate 5 · Time-series/market

Dataset, target, horizon, split, dan asumsi biaya ditetapkan lebih dulu
di ADR-0007. Data sudah diunduh dan dipin di `configs/datasets.yaml`
(versi 802, SHA256 `1ad97b18…`). Split, uji anti-lookahead, baseline
prior/logistic (`runs/019-phase5-baseline/`), dan backtest biaya
(`runs/030-phase5-backtest/`) sudah terukur. Gate 5 tetap `[ ]` karena
coverage, prediction-set size, abstain, dan temperature scaling time-series
belum diukur; risk gate ada sebagai pustaka murni (`jeumpa_market::risk`)
dengan 6 tes unit, belum dihubungkan ke backtest atau eksekusi.

- [x] Split kronologis dan anti-lookahead tests hijau: lima peran per
  tahun kalender (2012–2018 / 2019 / 2020 / 2021 / 2022+), embargo 1.440
  bar, aturan celah 5 menit, dan enam uji anti-lookahead lulus
  (`runs/015-phase5-split/`).
- [x] Target/horizon/unit didefinisikan: `ln(close(t+H)/close(t))`, H =
  5/60/1.440 menit, gerbang di 60 menit, kelas dari kuantil train
  (ADR-0007 §3–§4).
- [x] Pembanding model luar pada baris yang sama dengan baseline:
  `jeumpa-market/examples/phase5_scores.rs` (mode `plan`, `baseline`,
  `score`) dan `train/kronos_compare.py`. Kronos-mini (MIT, 4,1 M
  parameter) diukur di `runs/020-kronos-comparison/`: horizon 5 menit
  Brier 0,6191 / NLL 5,1433 / ECE 0,1684 / akurasi 0,5556 (297 baris)
  versus baseline 0,6076 / 1,0152 / 0,1154 / 0,5233 (300 baris); dengan 16
  jalur pada 297 baris yang sama (14 Desember 2026) 0,5670 / 2,2811 /
  0,1120 / 0,5892, jadi Brier, ECE, dan akurasi menang tetapi NLL masih
  kalah. Horizon
  60 menit 0,8500 / 9,4146 / 0,3063 / 0,4250 (40 baris) versus 0,6068 /
  1,0139 / 0,1298 / 0,5100. Horizon 1.440 menit diukur pada 14 Desember
  2026 di `runs/026-kronos-1440/` dengan sampel kecil: Kronos-mini 2 dari 4
  baris, dua jalur, 1,0000 / 13,8155 / 0,5000 / 0,5000 versus baseline
  0,5633 / 0,9532 / 0,3292 / 0,7500 pada 4 baris.   Dua jalur itu hanya
  memberi probabilitas 0; 0,5; atau 1, jadi angka 1.440 menit adalah bukti
  kelayakan jalan, bukan perkiraan performa. Kev-0.8B (Apache-2.0, LoRA di
  atas Qwen3.5-0.8B-Base) diukur pada dua baris yang sama di
  `runs/027-kev-1440/`: 0,6419 / 1,0859 / 0,0051 / 0,5000. ECE-nya paling
  kecil, tetapi ia hanya melihat 32 bar karena 512 bar melampaui konteks
  tervalidasi 8.192 token, dan akurasinya 0,5. Ini pembanding, bukan klaim
  Gate 5 lulus.
- [x] Spread, fee, slippage, dan latency dimasukkan ke backtest.
  `runs/030-phase5-backtest/` memakai biaya dasar fee 20 bps + spread 1 bps
  + slippage 5 bps per sisi dan latency 1 bar, memilih ambang di validation,
  serta melaporkan sensitivitas 0/20/30/40 bps dan latency 0/1. Biaya dasar
  rugi di ketiga horizon: net sum −0,4518 (5 menit), −0,6104 (60 menit),
  −0,3400 (1.440 menit).
- [x] Brier/NLL/calibration per horizon dan regime dilaporkan.
  `runs/019-phase5-baseline/` melaporkan per peran split;
  `runs/030-phase5-backtest/` melaporkan Brier, NLL, ECE, akurasi, dan
  perbandingan prior untuk setiap tahun test 2022–2026 di ketiga horizon.
- [x] Drift dan kegagalan model dicatat. Run 030 mencatat porsi kelas `flat`
  per tahun (43,6–69,5% versus 34,0% di train 60 menit), ECE ≥ 0,15 (2023
  untuk 5/60 menit; 2023–2026 untuk 1.440 menit), akurasi 1.440 menit di
  bawah prior di semua tahun, dan backtest rugi di semua tahun kecuali
  1.440 menit 2024 (7 transaksi).
- [x] Tidak ada live execution atau transaksi otomatis. Backtest 030 murni
  offline dan tidak memanggil `jeumpa-serve`; risk gate ada sebagai pustaka
  murni (`jeumpa_market::risk`, 6 tes) dan tetap terpisah. Belum ada
  eksekusi order.

## Gate 6 · Serving — PASSED dengan batas

Dimulai 2026-12-11 dengan CLI kecil: `jeumpa-serve predict --bundle <dir>
--json '<baris>'` memuat bundle v1, menjalankan graph lewat `jeumpa-onnx`
tanpa jaringan, dan mencetak probabilitas serta kelas terpilih. Ada 10 tes,
termasuk satu baris fixture yang dibandingkan dengan referensi onnxruntime
(selisih di bawah 2e-4).

Ditambah 2026-12-12: endpoint `POST /predict` di atas `Bundle::predict`,
dilayani `std::net` tanpa dependensi baru. Satu permintaan membawa satu
baris JSON, balasannya objek JSON yang sama dengan keluaran CLI; masukan
buruk dijawab 400, badan terlalu besar 413, metode salah 405, jalur salah
404. Ada 11 tes HTTP, salah satunya bicara HTTP ke soket sungguhan di
127.0.0.1, dan satu tes CLI menjalankan `serve` lalu mengirim permintaan.

Ditambah 2026-12-12: lapisan kompatibilitas protokol (`src/compat.rs`)
untuk OpenAI chat/completions, Anthropic Messages, dan Ollama
chat/generate/tags, plus `GET /v1/models` dan `GET /health`. Semua rute
membaca satu baris JSON berisi fitur dan menjawab dengan kelas yang sama.
Ada 12 tes tambahan; satu tes memeriksa 57 baris fixture dan memastikan
`/predict`, `/v1/chat/completions`, `/v1/messages`, dan `/api/generate`
memilih kelas yang sama dengan referensi onnxruntime. `Dockerfile` dan
`docs/deploy.md` mencatat cara menjalankannya di host.

Ditambah 2026-12-12: perintah `jeumpa-serve decide` mengeluarkan objek
keputusan sesuai `schemas/decision.schema.json` dari bundle yang sama,
lengkap dengan `config_hash` SHA-256 artefak dan `ms` terukur. Satu kelas
teratas dipakai sebagai `prediction_set` karena belum ada kalibrator
conformal; policy abstain memakai ambang, bukan set conformal.

Ditambah 2026-12-12: rute `POST /v1/systemone`, protokol yang dipakai Kev
dan Jev. Pertanyaan `choice` dijawab dengan probabilitas bundle; `noul`,
`score`, dan `box` dijawab `400` dengan `{"detail": ...}`. Tiga tes di
`tests/compat.rs` dan contoh `curl` di `docs/integrations.md`. Tanpa angka
perbandingan terhadap Kev atau Jev, karena bobot Kev puluhan GB dan Jev
butuh kunci.

Ditambah 2026-12-12: putaran belajar dari interaksi (`src/learn.rs`).
`serve --data <dir>` menambahkan setiap prediksi ke `observations.jsonl`
sebagai satu baris JSON dengan kunci hash FNV-1a 64 dari fitur. Baris ganda
dihitung `duplicate`; label kedua yang berbeda masuk `conflicts.jsonl` tanpa
menimpa label pertama; masukan tidak sah (lebar salah, NaN, label asing)
ditolak sebelum menulis. Baris terpotong dipindahkan ke `rejected.jsonl`
saat dataset dibuka ulang. Checkpoint menyimpan salinan dataset, `model.json`,
`model.onnx`, dan checksum tiap berkas; `restore` memakai checkpoint terbaru
yang checksum-nya cocok dan melewati yang rusak. Bila p95 latency pada
jendela 20 sampel terakhir melewati 500 ms atau laju galat melewati 0,05,
server memulihkan model dari checkpoint lalu memuat ulang bundle. Bobot
model tidak berubah saat inference: `learn export` menulis baris berlabel
untuk training offline, dan promosi tetap lewat gate. Ada 13 tes baru di
`tests/learn.rs` (63 tes di crate ini).

Ditambah 2026-12-12: latensi CLI diukur dan disimpan sebagai bukti
(`runs/021-cli-latency/`, harness `examples/cli_latency.rs`). Pada host
gVisor dengan 4 core dan 8 GiB, bundle WDBC: muat bundle p50 0,082 ms,
satu baris `predict` p50 0,0038 ms, satu baris `decide` p50 0,0257 ms
(pemeriksaan skema menambah ±22 µs), dan satu proses penuh p50 3,2 ms.
Tiga kali jalan memberi sebaran di bawah 10 % untuk jalur dalam proses dan
sampai ±0,7 ms untuk proses penuh. Batas: satu bundle 62 parameter, tanpa
HTTP, tanpa permintaan bersamaan, dan host-nya berbeda dari host Gate 3
(2 core, 4 GiB), jadi angka ini bukan klaim untuk graph besar.

Ditambah 2026-12-15: latensi HTTP diukur dan disimpan di
`runs/029-http-latency/` (harness `examples/http_latency.rs`, tiga kali
jalan, `errors` = 0). Pada host gVisor 4 core / 8 GiB dengan bundle WDBC:
satu permintaan `/predict` p50 0,864 ms, `/decision` p50 0,928 ms; dua
permintaan bersamaan memberi p50 1,410 ms dan 1,800 ms per permintaan,
dengan waktu dinding pasangan p50 1,820 ms dan 2,153 ms. Ekor `/decision`
saat bersamaan lebih berat (p95 8,486 ms, max 52,366 ms). Batas: satu host,
satu bundle, tanpa TLS atau keep-alive, dan hanya dua permintaan bersamaan.

Ditambah 2026-12-12: `POST /decision` mengeluarkan objek keputusan yang
sama dengan CLI, diperiksa terhadap skema sebelum dikirim. Policy bisa
diatur dari badan dengan `threshold` dan `no_abstain`; nilai yang salah
dijawab `400`. Ada tiga tes baru di `tests/http.rs` (16 tes di crate ini).
Jalur `decide` juga dijalankan tanpa jaringan: `./scripts/decision-offline.sh`
memanggilnya di dalam `unshare -rn` dan keluar 0, dengan bukti di
`runs/022-decision-offline/metrics.json`.

Ditambah 2026-12-18: endpoint `HEAD /`, `GET /api/version`, dan
`POST /api/show` ditambahkan agar `ollama list`, `ollama show`, dan
`ollama run` berjalan tanpa penyambung. `HEAD /` menjawab
`Ollama is running`, `/api/version` menjawab versi crate, dan `/api/show`
menerima badan kosong atau JSON. Tiga tes baru di `tests/compat.rs` (berkas
itu 20 tes). Batas: diuji lewat HTTP, belum dengan biner Ollama.

**Batas yang tetap berlaku:** belum ada envelope `state`/`question` seperti
di `docs/api.md`, permintaan belum diperiksa terhadap skema sendiri, tanpa
TLS, tanpa akun per pengguna, dan tanpa batas laju. Kunci API bersama yang
opsional (`--api-key` atau `JEUMPA_API_KEY`) sudah ada; tanpa kunci itu
endpoint tetap terbuka. WASM belum dibuat. Klaim yang boleh dipakai hanya
satu bundle WDBC (62 parameter) pada satu host.

Ditambah 2026-12-13: server melayani beberapa koneksi sekaligus, satu utas
per koneksi, dan `Bundle` dipakai bersama tanpa kunci karena hanya dibaca.
Dua tes baru di `tests/http.rs` mengirim dua permintaan bersamaan dan
membuktikan koneksi yang diam tidak menahan koneksi lain; berkas itu kini
15 tes, tiga di antaranya lewat soket sungguhan. Jumlah utas belum
dibatasi, dan jalur belajar (`--data`) tetap serial karena ia mengubah
`bundle` dan menulis checkpoint.

Ditambah 2026-12-15: self-training otonom berjalan offline lewat
`./scripts/self-train.sh` (ADR-0010). Replay dari split WDBC berisi 285
baris berlabel dan 227 tanpa label; 221 baris tanpa label diberi label semu
dari prediksi bundle lama (probabilitas ≥ 0,90). Kandidat dinilai pada 57
baris test berlabel: Brier 0,023053 / NLL 0,032529 / ECE 0,018000 / akurasi
0,982456 versus bundle lama 0,019805 / 0,029052 / 0,018375 / 0,982456. Gerbang
menahan kandidat karena Brier dan NLL tidak lebih rendah; bundle layanan
tetap `runs/002-wdbc-baseline`. Bukti: `runs/028-self-training/`, batas dan
cara jalan di `docs/self-training.md`.

- [x] Output sesuai JSON Schema, untuk CLI: `jeumpa-serve decide` dan
  `jeumpa-serve predict --decision`
  mengeluarkan objek `prediction` / `uncertainty` / `decision` / `metadata`
  dan memeriksanya terhadap `schemas/decision.schema.json` sebelum mencetak
  (validator tanpa dependensi di `jeumpa_decide::schema`). Delapan tes di
  `crates/jeumpa-serve/tests/decide.rs` menutup jawaban, abstain karena
  ambang, `--no-abstain`, determinisme, kelengkapan metadata, masukan
  salah, `predict --decision`, dan kontrol negatif bahwa bentuk pendek
  `predict` memang tidak lolos skema. `POST /decision` dan `POST /v1/decide`
  mengeluarkan objek yang sama lewat HTTP; `/v1/decide` adalah nama berversi
  dengan badan yang sama, dan tes `v1_decide_returns_the_schema_checked_decision_object`
  memastikan balasannya identik dengan `/decision` selain `metadata.ms`.

  Bukti yang direkam: `./scripts/decision-schema.sh` menulis
  `runs/025-decision-schema/` pada 2026-12-14. Skema dibaca dari berkas
  (`schemas/decision.schema.json`, SHA-256 `14b1e572…`, 4.273 byte) dan
  salinan `include_str!` di binary terbukti identik. Sepuluh dari sepuluh
  pemeriksaan lolos: CLI `decide`, CLI `predict --decision`, `POST
  /decision` jawaban (200, `choice` `malignant`), `POST /decision` abstain
  (200, `choice` `null`, `reason_code` `low_confidence`), `POST /v1/decide`
  (200, lolos skema, badan identik dengan `/decision`), masukan tiga fitur
  (400, bukan objek keputusan), 57 baris fixture lewat `decide_line`, dan
  dua kontrol negatif (bentuk pendek `predict` dan objek tanpa
  `uncertainty`/`decision`/`metadata` ditolak validator). Keluaran yang
  diperiksa disimpan sebagai `decision.json` dan `abstain.json` dengan hash
  yang dicatat di `metrics.json`. Batas: satu bundle 62 parameter, satu
  versi skema, HTTP hanya loopback, `/v1/decide` belum membaca envelope
  `state`/`question`, dan badan permintaan belum diperiksa terhadap skema
  permintaan.
- [x] Jalur decide tidak memanggil LLM atau network. Kode `decide_line`
  hanya memakai `jeumpa-onnx` dan `std`; tidak ada klien jaringan di crate
  ini. Uji isolasi: `unshare -rn ./target/release/jeumpa-serve decide` keluar
  0 dan keluarannya lolos skema (`runs/022-decision-offline/`).
- [x] Model/config/schema version tercatat. `metadata.model`
  (`nama@sesi`), `metadata.config_hash` (SHA-256 64 heksadesimal), dan
  `metadata.schema_version` ada di setiap objek keputusan; tes
  `post_decision_returns_the_schema_checked_object` memeriksa ketiganya.
- [x] Uji API dan CLI berhasil. CLI: 8 tes di `tests/decide.rs` dan 11 di
  `tests/cli.rs`. HTTP: 16 tes di `tests/http.rs`, termasuk `POST /predict`
  dan `POST /decision` lewat `handle` serta satu permintaan HTTP sungguhan
  di 127.0.0.1.
- [x] Dataset replay, checkpoint, dan pemulihan dicatat dan diuji
  (`src/learn.rs`, 13 tes). Ini bukti pengumpulan data dan rollback, bukan
  bukti model yang makin baik: belum ada training ulang dari data itu, dan
  belum ada angka akurasi dari data interaksi.

## Gate 7 · Agent — PASSED dengan batas (kerangka)

Dimulai 2026-12-13 sebagai kerangka di crate baru `jeumpa-agent`. Jalur
keputusan Fase 6 (`jeumpa-serve`) tidak diubah dan tidak bergantung pada
crate ini; keputusan desainnya di ADR-0009.

- [x] Sandbox membatasi filesystem dan network. `Sandbox` memakai satu akar
direktori yang dikanonikalisasi. Jalur absolut, `..`, `.jeumpa/`, symlink
yang keluar akar (termasuk symlink menggantung), berkas bukan UTF-8, dan
berkas di atas 256 KiB ditolak. Tidak ada kode jaringan di crate ini;
`tests/no_network.rs` memeriksa sumber dan manifest, dan
`./scripts/agent-sandbox.sh` menjalankan seluruh alur di dalam `unshare -rn`
setelah probe TCP keluar gagal (`unreachable`). Bukti:
`runs/023-agent-sandbox/metrics.json` — probe gagal, empat percobaan keluar
(`../`, absolut, symlink, `.jeumpa/`) ditolak dengan kode 2, dan berkas di
luar sandbox tetap `keep`.
- [x] Semua perubahan menghasilkan diff. `plan` hanya membaca dan menulis
unified diff tiga baris konteks ke `.jeumpa/diffs/<txn>.diff`; berkas kerja
baru berubah pada `apply`. Diff uji: `runs/023-agent-sandbox/changes.diff`
(dua berkas, SHA-256 `09eca088…19fef`), dan `apply` menolak bila isi berkas
berubah sejak usul (tes `a_changed_file_makes_the_plan_stale`).
- [x] Audit log dan human review tersedia. Setiap langkah menulis satu baris
JSON ke `.jeumpa/audit.jsonl` dengan rantai hash SHA-256; log dibaca ulang
dan diverifikasi saat dibuka, dan satu baris yang disunting membuatnya
gagal (`tests/agent.rs::edited_audit_log_fails_to_reopen`). `apply` menolak
sebelum review `approve` tercatat (kode 2) dan menolak penerapan kedua.
Bukti: `runs/023-agent-sandbox/audit.jsonl` (3 catatan: plan, review,
apply; verifikasi keluar 0, head `352be5e4…8a3639`).

- [x] Loop pemilih tindakan berbasis aturan ada (`src/action.rs`). Setiap
  langkah memilih satu tindakan dari keadaan di audit log: usul rencana
  berikutnya, review transaksi terbuka, terapkan transaksi yang sudah
  di-approve, atau berhenti. `approve` hanya bila semua jalur ada di bawah
  prefiks `--allow` dan isi baru di bawah batas byte; selain itu `reject`
  dan berkas kerja tidak disentuh. Setiap pilihan dicatat sebagai baris
  `select`, dan indeks rencana dibaca ulang dari log sehingga jalan ulang
  tidak mengusulkan rencana yang sama. Bukti:
  `runs/024-action-loop/metrics.json` — 8 langkah (3 usul, 2 approve, 1
  reject, 2 terapkan), 16 catatan audit, verifikasi rantai keluar 0, dan
  jalan ulang berhenti dengan 0 langkah. Crate ini kini punya 34 tes.

**Batas:** sandbox membatasi pustaka agen, bukan kernel — ini bukan jail OS;
review hanya mencatat nama, belum ada identitas terautentikasi; `apply`
tidak atomik terhadap galat disk; hanya teks UTF-8 sampai 256 KiB dan 32
operasi per rencana; loop pemilih tindakan berbasis aturan, bukan model
terlatih, dan belum ada izin per alat. Angka head audit berubah antar-jalan
karena waktu, jadi hanya hash diff yang bisa dibandingkan antar-run.

## Catatan metrik

- Brier Score mengukur kualitas probabilitas; definisi multiclass yang
  dipakai harus ditulis.
- NLL menghukum probabilitas sangat yakin yang salah.
- ECE bergantung pada strategi binning; jangan laporkan angka tanpa
  definisi bin dan count.
- Accuracy tidak menggantikan metrik probabilitas.
- Conformal coverage adalah sifat prosedur pada asumsi tertentu, bukan
  confidence individual pada satu prediksi.
