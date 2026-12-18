# Blueprint — urutan pembangunan probability-first

Aturan: jangan membangun modul sebelum dependensinya lulus gate. Jadwal
mingguan bukan komitmen; gate dan bukti yang menentukan progres.

## Fase 0 · Fondasi numerik — PASSED
- Tensor dan operasi numerik dasar.
- Linear/MLP dan XOR baseline.
- `runs/000-baseline/metrics.json`.
- `crates/jeumpa-core/USABLE.md`.
- Gate 0 lulus.

## Fase 1 · Probabilistic baseline — PASSED (sintetis + WDBC)
1. Definisikan satu tugas klasifikasi, label, populasi, dan target.
2. Buat majority/prior baseline.
3. Buat logistic regression baseline.
4. Buat small MLP sebagai pembanding.
5. Implementasikan distribusi probabilitas dan validasi jumlah probabilitas.
6. Implementasikan Brier Score, NLL, accuracy, confusion matrix.
7. Pisahkan train, validation, probability-calibration, conformal-calibration,
   dan final test.
8. Simpan manifest, seed, config hash, dataset revision, dan metrik.
→ Gate 1 lulus pada tugas sintetis: `runs/001-probability-baseline/`
  (`metrics.json`, `REPORT.md`) dan `crates/jeumpa-decide/USABLE.md`.
  Ulangi pada dataset nyata sebelum klaim di luar tugas sintetis.

## Fase 2 · Calibration, uncertainty, conformal — PASSED dengan batas
1. Temperature scaling dan pembanding uncalibrated.
2. ECE dengan binning terdokumentasi dan reliability diagram.
3. Split-conformal pada calibration split terpisah.
4. Prediction set, coverage, dan average set size.
5. Abstain/selective risk.
6. OOD/unbound baseline dan error analysis.
7. Laporkan hasil global dan per-subgroup bila ukuran sampel cukup.
→ Gate 2.

## Fase 3 · Rust inference dan ONNX — PASSED dengan batas
1. Tetapkan model artifact manifest dan versi schema.
2. Ekspor model terpilih ke ONNX.
3. Muat dan jalankan di Rust.
4. Bandingkan output Python dan Rust pada fixture yang sama.
5. Replay dengan model/config/input hash.
6. Ukur latency CPU, peak RAM, dan cold/warm behavior.
7. Uji offline dan batas 40M.
→ Gate 3.

## Fase 4 · Hierarchical/NCM — opsional

NCM di sini berarti Next-Concept Model. Urutan pengerjaan NCM → Laya →
Kronos dan syarat bukti tiap tahap ada di ADR-0006.
1. Tetapkan baseline pembanding yang sudah lulus Gate 1–3.
2. Implementasikan residual VQ hanya bila representasi bertingkat relevan.
3. Uji predictor coarse-to-fine.
4. Uji early exit berbasis uncertainty/conformal policy.
5. Bandingkan latency, Brier, NLL, ECE, coverage, set size, dan abstain.
6. Terima hanya jika manfaat terukur dan total parameter ≤40M.
→ Gate 4.

Status 2026-12-07: langkah 1–5 sudah dijalankan. Total parameter 530/3.472
(lolos batas) dan ECE/coverage di dalam toleransi, tetapi NLL 0,751/0,228
versus 0,671/0,119 untuk baseline Gate 1, Brier lebih buruk di luar satu
stderr, dan selective risk lebih buruk. Karena tidak ada manfaat terukur
pada langkah 5, langkah 6 tidak dijalankan: tahap B berhenti, Gate 4 tetap
`[ ]`, dan tidak ada lanjutan NCM yang lebih besar dari data ini. Bukti:
`runs/004-ncm-baseline/` dan `runs/013-ncm-latency/`.

## Fase 5 · Domain extension: time-series/market
1. Definisikan target, horizon, unit, dan label.
2. Buat baseline per horizon.
3. Prediksi distribusi/quantile, bukan hanya arah.
4. Split kronologis, anti-lookahead, dan drift analysis.
5. Backtest spread, fee, slippage, latency, dan risk gate.
6. Kronos-small menjadi kandidat pembanding, bukan asumsi default.

Laya dan Kronos hanya dipakai sebagai pembanding eksternal di `train/`;
keduanya tidak masuk jalur keputusan (ADR-0006).
→ Gate 5.

Status 2026-12-15: langkah 1–6 sudah berjalan pada dataset Bitstamp yang
dipin — target/horizon 5/60/1.440 menit, split per tahun kalender, embargo
satu hari, aturan celah 5 menit, dan enam uji anti-lookahead lulus
(`runs/015-phase5-split/`); baseline prior/logistic ada di
`runs/019-phase5-baseline/`; pembanding Kronos/Kev ada di
`runs/020-kronos-comparison/`, `runs/026-kronos-1440/`, dan
`runs/027-kev-1440/`; backtest dengan fee/spread/slippage/latency, metrik
per tahun, dan bendera drift/kegagalan ada di `runs/030-phase5-backtest/`.
Biaya dasar rugi di ketiga horizon. Risk gate ada sebagai pustaka murni
(`jeumpa_market::risk`) tanpa I/O dan belum dihubungkan ke backtest; coverage,
prediction-set size, abstain, dan temperature scaling time-series belum
diukur, jadi Gate 5 tetap `[ ]`.

## Fase 6 · Serving
1. CLI untuk structured prediction.
2. API lokal dengan JSON Schema.
3. Endpoint keputusan tidak memanggil LLM atau jaringan keluar.
4. Health/model metadata dan audit event.
5. WASM setelah runtime Rust stabil.
→ Gate 6.

## Fase 7 · Agen
1. Tool loop di sandbox, dengan pemilih tindakan berbasis aturan.
2. Tidak ada network egress selain yang diizinkan eksplisit.
3. Semua perubahan menjadi diff.
4. Human review dan audit log.
→ Gate 7.

## Optimisasi setelah baseline
- Q4/ternary quantization hanya setelah bottleneck terukur.
- Attention, bila kelak diimplementasikan, boleh dipakai sebagai eksperimen encoder; snapshot ini belum memuatnya (lihat ADR-0005 dan `docs/architecture.md`).
- Tidak ada training LLM/char-LM sebagai prasyarat probability engine.
