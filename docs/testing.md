# Testing dan evaluasi

## Matriks pengujian

| Tingkat | Yang diperiksa | Wajib |
|---|---|---|
| Unit | tensor, operasi, distribusi, calibration, conformal | tiap commit |
| Numerik | Rust/Python/reference parity | tiap gate |
| Probabilitas | finite, non-negative, sum-to-one | tiap predictor klasifikasi |
| Metrik | Brier, NLL, ECE, reliability bins | tiap evaluasi model |
| Integrasi | input → predictor → calibration → decision | tiap gate |
| Replay | input/model/config sama menghasilkan hasil sesuai kontrak | tiap gate |
| Split/leakage | tidak ada overlap atau future feature | sebelum training/backtest |
| Batas | total parameter ≤40M, core tanpa network | tiap gate |
| Runtime | latency dan peak RAM | Gate 3 dan setelah perubahan runtime |
| Manual | laptop/perangkat acuan | tiap gate |

## Definisi metrik

- **Brier Score:** rata-rata squared error antara vektor probabilitas
  dan one-hot label. Nyatakan apakah multiclass memakai jumlah kuadrat
  per sampel atau normalisasi lain.
- **NLL:** negative log likelihood dari probabilitas kelas benar,
  dengan kebijakan clipping numerik yang dicatat.
- **ECE:** weighted average gap antara confidence bin dan accuracy bin.
  Catat jumlah bin, equal-width/equal-mass, bin counts, dan sample size.
- **Reliability:** grafik probabilitas prediksi dibanding frekuensi aktual.
- **Coverage:** proporsi label benar yang tercakup dalam conformal set.
- **Average set size:** jumlah label rata-rata dalam conformal set.
- **Selective risk:** error rate pada subset prediksi yang tidak diabstain.

Accuracy dan confidence tidak menggantikan Brier/NLL/ECE.

## Calibration

Kalibrator dipasang setelah predictor dibekukan dan hanya di-fit pada
probability-calibration split. Evaluasi final tidak boleh dipakai untuk
memilih temperature atau threshold. Laporkan metrik sebelum dan sesudah
calibration; calibration tidak otomatis meningkatkan accuracy.

## Conformal

Conformal-calibration split harus terpisah dari training dan final test.
Catat nominal coverage, metode skor, sample count, empirical coverage,
dan average set size. Jelaskan asumsi exchangeability. Untuk time-series
dependent, jangan klaim jaminan standar tanpa metode yang sesuai.

## Toleransi dan determinisme

- Operasi f32 dibanding referensi: relative error <1e-5 untuk operasi
  yang memang dirancang agar memenuhi toleransi ini.
- Python/ONNX/Rust: tetapkan toleransi per operator/model; simpan fixture.
- Replay: sama persis hanya pada mode deterministik yang dikonfigurasi;
  jika lintas perangkat memakai toleransi, nyatakan toleransinya.
- Replay `jeumpa-ncm` lintas lingkungan diukur di
  `runs/010-replay-cross/`: identik byte demi byte antar-versi rustc
  (1.88.0 vs 1.100.1) pada target yang sama; lintas target
  (`wasm32-wasip1` di wasmtime) tokenizer identik, tetapi digest
  probabilitas predictor bergeser karena `exp`/`ln`/`tanh` berasal dari
  libm masing-masing target. Pada seed 1337 sintetis, metrik agregat
  berbeda ≤5e-5 dan keputusan (argmax, exit, set conformal, abstain)
  sama. Jangan mengklaim bit-exact lintas arsitektur untuk predictor.

## Batas dan perintah

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test --all
./scripts/verify.sh
./scripts/parity.sh   # ONNX parity, linear dan MLP
./scripts/gate3.sh    # replay lintas proses, latency/RAM, offline
./scripts/replay-cross.sh  # replay NCM lintas toolchain dan target
```

## Klaim yang dilarang

Jangan mengklaim model "70% yakin" sebagai probabilitas kejadian 70%
tanpa kalibrasi. Jangan mengklaim conformal menjamin setiap prediksi
individual. Jangan menulis latency/RAM/ECE sebagai hasil terukur tanpa
artefak di `runs/`.
