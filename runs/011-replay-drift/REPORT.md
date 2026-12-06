# Geseran metrik NCM lintas lingkungan pada 10 seed

Status: **diukur 2026-12-06**. Direktori ini menjawab satu pertanyaan:
ketika replay lintas lingkungan diperluas dari satu seed ke sepuluh seed,
apakah yang bergeser tetap hanya digest probabilitas, atau ada keputusan
yang ikut berubah?

Seed yang dipakai sama dengan sweep tahap B: sintetis 1337–1346
(`synthetic-gaussian-blobs-3class`). Untuk setiap seed dan setiap
lingkungan, harness menjalankan `ncm_baseline` penuh (menulis
`metrics.json`) dan `--replay` (satu baris digest). Setiap lingkungan
dibandingkan dengan host pada seed yang sama. Latency dikecualikan karena
memang berbeda antar-mesin.

Perintah: `./scripts/replay-drift.sh` (menulis `report.txt` dan
`summary.json`). Lingkungan yang tidak tersedia dilaporkan `skip`; dengan
`JEJUMA_REPLAY_REQUIRE=1` ia menjadi kegagalan.

## Lingkungan

| id | target | runner | seed |
|---|---|---|---:|
| host | `x86_64-unknown-linux-gnu` | native, rustc 1.100.1 | 10 |
| aarch64-unknown-linux-gnu | `aarch64-unknown-linux-gnu` | qemu-aarch64-static 7.2.0 (user-mode), rustc 1.100.1 | 10 |
| wasm32-wasip1 | `wasm32-wasip1` | wasmtime 48.0.11, rustc 1.100.1 | 10 |

## Hasil

| lingkungan | medan keputusan identik | replay exact/drift/mismatch | medan numerik berbeda | max \|selisih\| | medan |
|---|---:|---:|---:|---:|---|
| aarch64-unknown-linux-gnu | 10/10 | 0/10/0 | 31/1190 | 3,76e-4 | `temperature.fine` |
| wasm32-wasip1 | 10/10 | 0/10/0 | 79/1190 | 3,78e-4 | `temperature.coarse` |

Tidak ada satu seed pun yang berubah pada medan keputusan:

- `tau`, `margin`, `test_exit_rate`, jumlah parameter;
- accuracy dan confusion matrix ketiga jalur;
- `empty_sets`, `singleton_sets`, seluruh angka abstain dan selective
  risk.

Perubahan hanya ada pada besaran probabilitas/kalibrasi. Selisih
terbesar seluruh 10 seed adalah 3,78e-4, yaitu temperature hasil fitting;
metrik agregat bergeser jauh lebih kecil:

| medan | aarch64 max \|Δ\| | wasm32 max \|Δ\| |
|---|---:|---:|
| `temperature.fine` | 3,76e-4 | 3,76e-4 |
| `temperature.coarse` | 0 (identik) | 3,78e-4 |
| `paths.fine.ece` | 4,7e-5 | 4,7e-5 |
| `paths.fine.nll` | 1,5e-5 | 1,5e-5 |
| `paths.fine.brier` | 1,1e-5 | 1,1e-5 |
| `paths.combined.nll` | 9e-6 | 1,7e-5 |
| `paths.combined.brier` | 7e-6 | 9e-6 |

**aarch64 tidak menggeser seluruh jalur.** Digest replay seed 1337:
`codes` dan `coarse` sama persis dengan host
(`coarse=fnv1a64:0x101234a9968c688d`), hanya `probs` (gabungan, yang
memuat fine path) berbeda; `dataset.sha256` juga identik di 10 seed.
Semua medan yang berbeda berada di `fine`/`combined`, konsisten dengan
`tanh` di hidden layer fine path. Coarse path hanya memakai lapisan
linear, sehingga tidak terpengaruh.

**wasm32 menggeser lebih luas.** Digest `coarse` berbeda dan
`dataset.sha256` berbeda di 10 seed karena fitur sintetis lahir dari
Box–Muller yang memakai `ln`; temperature coarse dan fine dua-duanya
bergeser. Ini sesuai dengan libm compiled-in wasm yang berbeda pada
`exp`, `ln`, dan `tanh` sekaligus.

## Batas klaim

- aarch64 adalah **biner native ARM 64-bit** (ELF, bukan bytecode), tetapi
  dijalankan lewat emulasi user-mode qemu di host x86-64. Ia membuktikan
  ISA, ABI, dan libm aarch64 yang berbeda; ia bukan pengukuran pada
  perangkat keras ARM fisik dan tidak mengukur latency ARM.
- Hanya tugas sintetis dan satu versi rustc (1.100.1). WDBC tidak
  diulang di sini karena fitur dan split-nya sudah dicakup sweep tahap B;
  klaim tetap dibatasi pada yang diukur.
- Digest membuktikan ketidaksamaan, bukan kebenaran numerik. Angka
  "max |Δ|" adalah hasil terukur 10 seed ini, bukan jaminan untuk data
  lain.
- Semua keputusan sama, tetapi probabilitas tidak bit-identik. Klaim yang
  sah: **replay lintas arsitektur mempertahankan keputusan dan bergeser
  <4e-4 pada besaran; bukan bit-exact.** Untuk bit-exact, lihat
  `docs/adr/0008-libm-deterministik.md`.

## Cara mereproduksi

```bash
rustup target add wasm32-wasip1 aarch64-unknown-linux-gnu

# wasmtime: rilis resmi bytecodealliance, taruh di PATH
# zig: https://ziglang.org/download (dipakai scripts/replay-aarch64-linker.sh)
# qemu-user-static: https://github.com/multiarch/qemu-user-static/releases
# sysroot aarch64: rootfs ubuntu-base arm64, mis.
#   https://cdimage.ubuntu.com/ubuntu-base/releases/24.04/release/

JEJUMA_REPLAY_AARCH64_SYSROOT=/path/ke/rootfs ./scripts/replay-drift.sh
SEEDS="1337 1338" ./scripts/replay-drift.sh
```

Tanpa zig/qemu, skrip melaporkan `skip` untuk aarch64 dan tetap
menghasilkan perbandingan host versus wasm.
