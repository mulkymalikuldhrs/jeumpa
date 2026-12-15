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
  (1.88.0 vs 1.100.1) pada target yang sama; tokenizer identik di
  `wasm32-wasip1` (wasmtime) dan `aarch64-unknown-linux-gnu` (ELF ARM
  native di qemu-user). Digest probabilitas predictor bergeser karena
  `exp`/`ln`/`tanh` berasal dari libm masing-masing target. Pada aarch64
  hanya fine path (`tanh`) yang bergeser; `coarse` dan digest dataset
  tetap sama. Pada 10 seed sintetis (`runs/011-replay-drift/`) seluruh
  medan keputusan (argmax, exit, set conformal, abstain, confusion)
  identik; selisih numerik maksimum 3,78e-4 pada temperature dan
  ≤1,7e-5 pada NLL/Brier agregat. Jangan mengklaim bit-exact lintas
  arsitektur untuk predictor; usulan perbaikannya ada di ADR-0008.

## MSRV

`rust-version = "1.88"` di `Cargo.toml` adalah versi terendah yang
benar-benar bisa membangun workspace. rustc 1.85.0 gagal karena
`slice::as_chunks` masih unstable di versi itu. `./scripts/verify.sh`
menjalankan `cargo +1.88.0 check --workspace --all-targets` bila
toolchain 1.88.0 terpasang, dan melewatinya dengan pesan bila tidak.

## Contoh prediksi

```bash
# 1. Satu baris dari data yang di-commit, lewat stdin
printf '{"features":[%s]}\n' "$(sed -n 2p data/wdbc/wdbc.csv | cut -d, -f2-)" \
  | cargo run --release -p jeumpa-serve -- predict --bundle runs/002-wdbc-baseline

# 2. Baris yang sama sebagai objek keputusan, diperiksa terhadap skema
printf '{"features":[%s]}\n' "$(sed -n 2p data/wdbc/wdbc.csv | cut -d, -f2-)" \
  | cargo run --release -p jeumpa-serve -- predict --bundle runs/002-wdbc-baseline --decision
```

Contoh 1 mencetak `probabilities`, `prediction`, dan `prediction_index`.
Contoh 2 mencetak objek `prediction`/`uncertainty`/`decision`/`metadata`
sesuai `schemas/decision.schema.json`. Keduanya memakai baris WDBC pertama
dan bundle yang di-commit, jadi keluarannya bisa dibandingkan. Probabilitas
di bawah `1e-4` dicetak dengan eksponen (`2.4613577e-26`), bukan deretan
nol.

## Batas dan perintah

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test --all
./scripts/verify.sh
./scripts/parity.sh   # ONNX parity, linear dan MLP
./scripts/gate3.sh    # replay lintas proses, latency/RAM, offline
./scripts/replay-cross.sh  # replay NCM lintas toolchain, target, dan aarch64
./scripts/replay-drift.sh  # geseran metrik 10 seed lintas lingkungan
./scripts/phase5-split.sh  # split kronologis + uji anti-lookahead (Fase 5)
./scripts/agent-sandbox.sh  # sandbox, diff, review, audit log (Gate 7)
./scripts/agent-action-loop.sh  # loop pemilih tindakan (Gate 7)
./scripts/self-train.sh      # self-training offline dengan gerbang promosi
./scripts/http-latency.sh   # latensi HTTP satu dan dua permintaan bersamaan
```

Split/leakage time-series: `runs/015-phase5-split/` menjalankan lima peran
per tahun kalender dengan embargo 1.440 bar, membuang horizon yang
melewati celah >5 menit, dan menguji bahwa fitur hanya membaca bar ≤ `t`.
Ubah aturan itu hanya lewat ADR-0007, bukan diam-diam di kode.

## Klaim yang dilarang

Jangan mengklaim model "70% yakin" sebagai probabilitas kejadian 70%
tanpa kalibrasi. Jangan mengklaim conformal menjamin setiap prediksi
individual. Jangan menulis latency/RAM/ECE sebagai hasil terukur tanpa
artefak di `runs/`.
