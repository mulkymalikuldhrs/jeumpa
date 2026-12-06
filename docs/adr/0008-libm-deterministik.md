# ADR-0008 — libm deterministik untuk replay lintas arsitektur

- Status: usul (belum diterapkan)
- Tanggal: 2026-12-06
- Prinsip: #5 (replay atau tidak dihitung), #7 (offline-first), #9 (terbuka dan tercatat)
- Terkait: ADR-0006 (jalur NCM), `runs/010-replay-cross/`,
  `runs/011-replay-drift/`

## Konteks

Replay lintas lingkungan sudah diukur, bukan diasumsikan:

- `runs/010-replay-cross/`: dua versi rustc pada target yang sama
  menghasilkan output identik byte demi byte; `wasm32-wasip1` dan
  `aarch64-unknown-linux-gnu` menghasilkan tokenizer identik, tetapi
  digest probabilitas predictor berbeda.
- `runs/011-replay-drift/`: pada 10 seed, kedua target mempertahankan
  seluruh medan keputusan, dengan selisih numerik maksimum 3,78e-4
  (temperature) dan ≤1,7e-5 pada NLL/Brier agregat. aarch64 hanya
  bergeser di fine path (`tanh`); wasm bergeser di coarse dan fine serta
  pada digest dataset (Box–Muller memakai `ln`).

Penyebabnya adalah `exp`, `ln`, dan `tanh` yang diambil dari libm target
masing-masing. Aritmetika dasar (`+`, `−`, `×`, `÷`, `sqrt`) mengikuti
IEEE-754 sehingga kode tokenizer tidak berubah.

Piagam #5 mewajibkan "input, model, dan konfigurasi yang sama
menghasilkan output yang sama sesuai kontrak determinisme", tetapi
kontrak itu belum mendefinisikan apakah "sama" berarti bit-identik
lintas ISA. Saat ini jawabannya: identik lintas versi compiler pada
target yang sama; lintas ISA hanya untuk keputusan, bukan bit.

## Keputusan

**Kita mengusulkan** mengganti seluruh pemakaian `exp`, `ln`, dan `tanh`
di jalur keputusan (`jeumpa-core::Rng::next_normal`,
`jeumpa-decide` calibration/softmax, dan `jeumpa-ncm::MlpHead`) dengan
`libm` crate — implementasi Rust murni dari libm musl — dipin pada satu
versi persis, sehingga bit yang dihasilkan sama di setiap target yang
dikompilasi Rust.

ADR ini belum diterapkan. Ia baru menjadi keputusan yang mengikat
setelah:

1. dependensi dicatat dengan lisensi yang kompatibel (lihat bawah);
2. seluruh angka `runs/` diregenerasi di sesi baru;
3. replay 10 seed lintas host/wasm/aarch64 bebas `drift`.

Lisensi `libm` crate: MIT OR Apache-2.0 — kompatibel dengan lisensi
proyek. Alasan memilih crate ini: satu-satunya dependensi baru, tanpa
`unsafe` di API yang dipakai, tanpa jaringan, dan tersedia offline di
crates.io yang sudah dipakai build.

## Alternatif yang ditolak

- **Biarkan libm platform dan simpan golden per target** — setiap target
  baru butuh golden sendiri, klaim replay lintas ISA tidak pernah bisa
  dibuat, dan drift hanya terdeteksi bila ada yang menjalankan harness.
- **Implementasi polinomial sendiri** — menghindari dependensi, tetapi
  memindahkan risiko kebenaran numerik ke kode yang harus dirawat dan
  diuji sendiri; bisa dipertimbangkan sebagai kelanjutan ADR ini bila
  `libm` crate bermasalah.
- **Aritmetika fixed-point** — mengubah numerik model dan training,
  lingkupnya jauh lebih besar, dan memutus kesetaraan dengan angka
  training Python.
- **Mengompilasi libm C ke setiap build** — menambah toolchain C pada
  build `jeumpa-core`, memperbesar matriks reproduksi, dan bertentangan
  dengan build Rust murni yang sekarang.

## Konsekuensi

Baik: klaim replay bit-exact lintas arsitektur menjadi dapat diuji
dengan satu set golden; tidak perlu golden per target; drift tidak lagi
disembunyikan oleh "toleransi" yang berbeda-beda.

Buruk: menambah satu dependensi; `exp`/`ln`/`tanh` Rust murni bisa lebih
lambat dari glibc dan harus diukur ulang terhadap target <500 ms; semua
angka di `runs/008-ncm-tokenizer`, `runs/009-ncm-baseline`,
`runs/010-replay-cross`, `runs/011-replay-drift`, dan
`runs/004-ncm-baseline` berubah dan harus ditulis sebagai sesi baru, bukan
ditimpa diam-diam.

Yang harus diubah bila diterapkan: `Cargo.toml` workspace dan crate
`jeumpa-core`/`jeumpa-decide`/`jeumpa-ncm`; tes yang mengunci nilai
lama; laporan dan tabel di `docs/`; klaim latency Gate 3.

## Cara memverifikasi

1. `cargo tree` menunjukkan satu versi `libm`, dan ADR ini memuat
   lisensinya.
2. `./scripts/replay-cross.sh` dan `./scripts/replay-drift.sh` pada 10
   seed melaporkan `match`/tanpa drift untuk host, wasm32-wasip1, dan
   aarch64-unknown-linux-gnu, termasuk digest `probs`, `coarse`, dan
   `dataset.sha256`.
3. Latency Gate 3 diukur ulang pada build release; klaim <500 ms hanya
   boleh dipertahankan bila masih terukur.
4. Angka baru berada di direktori `runs/` baru dengan `REPORT.md` yang
   menyebut ADR ini; tidak ada pencampuran angka lama dan baru dalam satu
   tabel.

Ditinjau setelah implementasi, atau lebih cepat bila Gate 4/5 memerlukan
klaim replay bit-exact lintas arsitektur.
