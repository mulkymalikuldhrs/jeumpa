# Replay lintas lingkungan — NCM tahap A/B

Status: **sebagian bit-exact, sebagian bertoleransi** (diukur 2026-12-05,
diperluas 2026-12-06 dengan biner aarch64 native, **dijalankan ulang
2026-12-10 pada kode sekarang**). Replay yang sudah ada hanya
membandingkan dua proses di mesin yang sama. Direktori ini menambahkan
tiga sumbu: versi compiler, target bytecode, dan ISA native. Golden-nya
tetap artefak yang sudah di-commit:

- tokenizer: `runs/008-ncm-tokenizer/metrics.json` (byte demi byte),
- predictor: baris replay seed 1337 sintetis di
  `runs/004-ncm-baseline/replay.txt` (path kanonik; isinya byte-identik
  dengan arsip `runs/009-ncm-baseline/replay.txt`)
  (`codes=fnv1a64:0xe75bdfa5df6b5fb1`,
  `probs=fnv1a64:0x517cd6ecad86e827`,
  `coarse=fnv1a64:0x101234a9968c688d`).

Perintah: `./scripts/replay-cross.sh` (menulis `report.txt` di direktori
ini). `JEJUMA_REPLAY_REQUIRE=1` mengubah lingkungan yang tidak tersedia
menjadi kegagalan, bukan `skip`.

## Jalankan ulang 2026-12-10

Skrip dijalankan lagi pada kode `main` setelah commit `5934c35`, dengan
`JEJUMA_REPLAY_REQUIRE=1`, `JEJUMA_REPLAY_TOOLCHAINS=1.88.0`, zig 0.14.1
sebagai cross linker, qemu-aarch64-static 7.2.0, dan rootfs aarch64 lokal.
Keempat lingkungan benar-benar dieksekusi; tidak ada `skip`, jadi
`result:` diakhiri dengan `2 environment(s) drift` dan skrip keluar 0.

| id | target | rustc | runner | tokenizer | replay |
|---|---|---|---:|---|---|
| host | `x86_64-unknown-linux-gnu` | 1.100.1 | native | match | match |
| toolchain-1.88.0 | `x86_64-unknown-linux-gnu` | 1.88.0 | native | match | match |
| wasm32-wasip1 | `wasm32-wasip1` | 1.100.1 | wasmtime 48.0.11 | match | **drift** |
| target-aarch64-unknown-linux-gnu | `aarch64-unknown-linux-gnu` | 1.100.1 | qemu-aarch64-static 7.2.0 (user-mode) | match | **drift** |

Hasilnya sama dengan pengukuran 2026-12-06. `report.txt` yang baru hanya
berbeda di satu baris dari versi sebelumnya: jalur golden sekarang
`runs/004-ncm-baseline/replay.txt`, bukan arsip `runs/009-ncm-baseline/`.
Digest drift juga tidak berubah:

| lingkungan | `probs` | `coarse` |
|---|---|---|
| host (golden) | `0x517cd6ecad86e827` | `0x101234a9968c688d` |
| wasm32-wasip1 | `0x1d15e17ff8cb3150` | `0xb97a3e015ab15817` |
| aarch64-unknown-linux-gnu | `0x6feb84ec0eabd35a` | `0x101234a9968c688d` |

Jadi aarch64 hanya bergeser di fine path (`probs`), sementara `coarse`
sama dengan host; wasm bergeser di keduanya.

Artefak `metrics.json` di kedua subdirektori ikut ditulis ulang. Angka
model tidak berubah (accuracy, Brier, NLL, ECE, conformal, abstain semua
sama dengan tabel di bawah). Yang berubah hanya tiga hal: `session` (kini
`010-replay-cross`, mengikuti direktori tujuan), `limits` yang menyebut
`summary.json` di direktori itu (berkas itu memang tidak ada di sini; ini
keluaran harness, bukan angka run), dan blok `latency` karena harness
`ncm_baseline` sekarang mencatat metode, p50, jalur `routed`, dan baseline
logistic. Latensi bukan klaim replay: routed 27,6 µs/baris di host dan
1,57 µs/baris di wasm, hanya berlaku untuk mesin dan build ini.

## Lingkungan yang benar-benar dijalankan (2026-12-06)

Tabel ini dari pengukuran 2026-12-06; jalankan ulang 2026-12-10 di atas
menghasilkan baris yang sama, dengan nama id aarch64 yang ditulis skrip
sebagai `target-aarch64-unknown-linux-gnu`.

| id | target | rustc | runner | tokenizer | replay predictor |
|---|---|---|---:|---|---|
| host | `x86_64-unknown-linux-gnu` | 1.100.1 | native | match | match |
| toolchain-1.88.0 | `x86_64-unknown-linux-gnu` | 1.88.0 | native | match | match |
| wasm32-wasip1 | `wasm32-wasip1` | 1.100.1 | wasmtime 48.0.11 | match | **drift** |
| aarch64-unknown-linux-gnu | `aarch64-unknown-linux-gnu` | 1.100.1 | qemu-aarch64-static 7.2.0 (user-mode) | match | **drift** |

Bukti mentah: `runs/010-replay-cross/report.txt`, metrik wasm di
`wasm32-wasip1/synthetic-seed-1337/metrics.json`, dan metrik aarch64 di
`aarch64-unknown-linux-gnu/synthetic-seed-1337/metrics.json`.
Pengukuran 10 seed ada di `runs/011-replay-drift/`.

Hasil per sumbu:

1. **Lintas versi compiler, target sama — identik byte demi byte.**
   rustc 1.88.0 dan 1.100.1 menghasilkan JSON tokenizer yang sama persis
   dan baris replay predictor yang sama persis, termasuk digest
   probabilitas. Jadi versi LLVM/rustc tidak menggeser aritmetika f32 di
   jalur ini.
2. **Lintas target — tokenizer identik, predictor bergeser.**
   Di `wasm32-wasip1` (pointer 32-bit, backend wasm, libm berbeda)
   tokenizer tetap identik byte demi byte: seluruh kode VQ sama. Tetapi
   digest probabilitas predictor berbeda. Medan keputusan pada baris
   replay (`task`, `seed`, `tau`, `margin`, `exit=0.825000`, `params=530`,
   `codes`) tetap sama; hanya `probs` dan `coarse` yang berbeda.
3. **Lintas ISA — biner aarch64 native, bukan bytecode.**
   `aarch64-unknown-linux-gnu` dikompilasi sebagai ELF ARM 64-bit dan
   dijalankan dengan qemu-aarch64-static (emulasi user-mode). Tokenizer
   identik byte demi byte. Digest replay seed 1337: `codes` dan `coarse`
   **sama persis** dengan host (`0xe75bdfa5df6b5fb1` dan
   `0x101234a9968c688d`), hanya `probs` yang berbeda. Jadi drift aarch64
   terbatas pada fine path (`tanh`), bukan pada seluruh model.

## Seberapa besar pergeseran lintas target

Perbandingan `metrics.json` seed 1337 sintetis, host
(`runs/009-ncm-baseline/synthetic/seed-1337/`) versus wasm32
(`wasm32-wasip1/synthetic-seed-1337/`):

| medan | host | wasm32-wasip1 | selisih absolut |
|---|---:|---:|---:|
| `temperature.coarse` | 1,221540 | 1,221525 | 1,5e-5 |
| `temperature.fine` | 1,027431 | 1,027807 | 3,8e-4 |
| `coarse.brier` | 0,444143 | 0,444143 | <1e-6 |
| `coarse.nll` | 0,769434 | 0,769433 | 1e-6 |
| `fine.brier` | 0,435281 | 0,435270 | 1,1e-5 |
| `fine.nll` | 0,729389 | 0,729374 | 1,5e-5 |
| `fine.ece` | 0,081429 | 0,081382 | 4,7e-5 |
| `combined.brier` | 0,443537 | 0,443529 | 8e-6 |
| `combined.nll` | 0,762545 | 0,762536 | 9e-6 |

Yang **sama persis**: accuracy dan confusion matrix ketiga jalur,
`empirical_coverage`, `average_set_size`, seluruh angka abstain dan
selective risk, serta `exit` pada baris replay. Yang berbeda juga
`dataset.sha256` (host `f106d4b9…`, wasm `3dda9ecb…`), karena digest itu
dihitung dari fitur pada 6 desimal dan fitur sintetis lahir dari
Box–Muller yang memakai `ln`.

Sebabnya: `ln`, `exp`, dan `tanh` di `jeumpa-core::Rng`,
`jeumpa-ncm::predictor`, dan `jeumpa-decide` berasal dari libm target
masing-masing (glibc di host, implementasi compiled-in di wasm). Operasi
tersebut tidak dijamin identik bit antar-libm. Aritmetika dasar
(`+`, `−`, `×`, `÷`, `sqrt`) tetap sesuai IEEE-754 sehingga kode
tokenizer tidak berubah.

## Batas klaim

- aarch64 dijalankan sebagai **biner native ARM 64-bit** (ELF), tetapi
  lewat emulasi user-mode qemu di host x86-64. Ia membuktikan ISA, ABI,
  dan libm aarch64 yang berbeda, bukan perangkat keras ARM fisik, dan
  tidak mengukur latency ARM.
- `wasm32-wasip1` adalah target bytecode: ia membuktikan aritmetika dan
  libm yang berbeda, bukan ISA fisik.
- Versi compiler tertua yang dicoba adalah 1.88.0. 1.85.0 gagal build
  karena `slice::as_chunks` masih unstable di versi itu; jadi MSRV
  efektif proyek ini ≥ 1,88, bukan angka yang diklaim di dokumen lain.
- Direktori ini mengukur satu seed (1337) dan satu tugas (sintetis).
  Toleransi 5e-5 di atas adalah **hasil terukur untuk kasus ini**, bukan
  jaminan; perluasan 10 seed ada di `runs/011-replay-drift/` dengan
  selisih maksimum 3,78e-4 pada temperature dan ≤1,7e-5 pada NLL agregat.
- Digest FNV-1a/SHA-256 membuktikan ketidaksamaan, bukan kebenaran
  numerik. Tidak ada latency yang dibandingkan; latency memang berbeda
  antar-mesin.
- Replay lintas **proses** tetap yang paling kuat: `replay=drift` di sini
  berarti "medan keputusan sama, probabilitas tidak bit-identik", bukan
  "replay gagal".

## Cara mereproduksi

```bash
rustup toolchain install 1.88.0 --profile minimal
rustup target add wasm32-wasip1 aarch64-unknown-linux-gnu

# wasmtime: unduh rilis resmi, taruh di PATH
# https://github.com/bytecodealliance/wasmtime/releases
# zig: https://ziglang.org/download (dipakai scripts/replay-aarch64-linker.sh)
# qemu-user-static: https://github.com/multiarch/qemu-user-static/releases
# rootfs aarch64: https://cdimage.ubuntu.com/ubuntu-base/releases/24.04/release/

export JEJUMA_REPLAY_AARCH64_SYSROOT=/path/ke/rootfs
./scripts/replay-cross.sh
JEJUMA_REPLAY_REQUIRE=1 JEJUMA_REPLAY_TOOLCHAINS="1.88.0" ./scripts/replay-cross.sh
```

## Tindak lanjut bila bit-exact lintas arsitektur dibutuhkan

Ganti `exp`/`ln`/`tanh` di jalur keputusan dengan libm Rust murni yang
dipin, atau implementasi deterministik sendiri. Usulannya sudah dicatat
di `docs/adr/0008-libm-deterministik.md`; itu perubahan produk yang
mengubah semua angka di `runs/`, jadi harus diputuskan lewat ADR, bukan
lewat skrip uji ini. Sampai itu ada, klaim yang sah adalah: **identik
lintas versi compiler pada target yang sama; lintas ISA untuk tokenizer,
sedangkan predictor mempertahankan keputusan dan bergeser di bawah 4e-4
pada besaran (10 seed: `runs/011-replay-drift/`).**
