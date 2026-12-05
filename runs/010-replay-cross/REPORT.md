# Replay lintas lingkungan — NCM tahap A/B

Status: **sebagian bit-exact, sebagian bertoleransi** (diukur 2026-12-05).
Replay yang sudah ada hanya membandingkan dua proses di mesin yang sama.
Direktori ini menambahkan dua sumbu: versi compiler dan target/arsitektur
lain. Golden-nya tetap artefak yang sudah di-commit:

- tokenizer: `runs/008-ncm-tokenizer/metrics.json` (byte demi byte),
- predictor: baris replay seed 1337 sintetis di
  `runs/009-ncm-baseline/replay.txt`
  (`codes=fnv1a64:0xe75bdfa5df6b5fb1`,
  `probs=fnv1a64:0x517cd6ecad86e827`,
  `coarse=fnv1a64:0x101234a9968c688d`).

Perintah: `./scripts/replay-cross.sh` (menulis `report.txt` di direktori
ini). `JEJUMA_REPLAY_REQUIRE=1` mengubah lingkungan yang tidak tersedia
menjadi kegagalan, bukan `skip`.

## Lingkungan yang benar-benar dijalankan

| id | target | rustc | runner | tokenizer | replay predictor |
|---|---|---|---:|---|---|
| host | `x86_64-unknown-linux-gnu` | 1.100.1 | native | match | match |
| toolchain-1.88.0 | `x86_64-unknown-linux-gnu` | 1.88.0 | native | match | match |
| wasm32-wasip1 | `wasm32-wasip1` | 1.100.1 | wasmtime 48.0.11 | match | **drift** |

Bukti mentah: `runs/010-replay-cross/report.txt` dan
`runs/010-replay-cross/wasm32-wasip1/synthetic-seed-1337/metrics.json`.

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

- Yang diuji **bukan** ARM/x86-32 native. `wasm32-wasip1` adalah target
  bytecode: ia membuktikan aritmetika dan libm yang berbeda, bukan ISA
  fisik yang berbeda. Host ini tidak punya root, `qemu-user`, atau cross
  linker, jadi `aarch64`/`i686` native tidak bisa dijalankan di sini.
- Versi compiler tertua yang dicoba adalah 1.88.0. 1.85.0 gagal build
  karena `slice::as_chunks` masih unstable di versi itu; jadi MSRV
  efektif proyek ini ≥ 1,88, bukan angka yang diklaim di dokumen lain.
- Hanya satu seed (1337) dan satu tugas (sintetis). Toleransi 5e-5 di
  atas adalah **hasil terukur untuk kasus ini**, bukan jaminan.
- Digest FNV-1a/SHA-256 membuktikan ketidaksamaan, bukan kebenaran
  numerik. Tidak ada latency yang dibandingkan; latency memang berbeda
  antar-mesin.
- Replay lintas **proses** tetap yang paling kuat: `replay=drift` di sini
  berarti "medan keputusan sama, probabilitas tidak bit-identik", bukan
  "replay gagal".

## Cara mereproduksi

```bash
rustup toolchain install 1.88.0 --profile minimal
rustup target add wasm32-wasip1

# wasmtime: unduh rilis resmi, taruh di PATH
# https://github.com/bytecodealliance/wasmtime/releases

./scripts/replay-cross.sh
JEJUMA_REPLAY_REQUIRE=1 JEJUMA_REPLAY_TOOLCHAINS="1.88.0" ./scripts/replay-cross.sh
```

## Tindak lanjut bila bit-exact lintas arsitektur dibutuhkan

Ganti `exp`/`ln`/`tanh` di jalur keputusan dengan implementasi
deterministik sendiri (polinomial dengan pembulatan tetap) atau bawa
libm yang dipin ke dalam build. Itu perubahan produk yang mengubah semua
angka di `runs/`, jadi harus diputuskan lewat ADR, bukan lewat skrip uji
ini. Sampai itu ada, klaim yang sah adalah: **identik lintas versi
compiler pada target yang sama; lintas target hanya untuk tokenizer,
sedangkan predictor bergeser di bawah 4e-4 pada satu seed.**
