# Laporan tahap A — tokenizer residual-VQ (`jeumpa-ncm`)

- Tanggal: 2026-12-05
- Tahap: ADR-0006 tahap A (NCM-1)
- Perangkat: CPU x86-64, Linux, build `--release` untuk angka latensi
- Perintah:
  `cargo run -p jeumpa-ncm --bin tokenizer_evidence > runs/008-ncm-tokenizer/metrics.json`
  dan `... -- --timing` untuk latensi
- Bukti: `runs/008-ncm-tokenizer/metrics.json` (deterministik, tanpa waktu)
  dan `crates/jeumpa-ncm/tests/evidence.rs`

## Mengapa run ini ada

Kode tokenizer sudah diuji, tetapi aturan proyek adalah "tanpa angka tanpa
bukti di `runs/`": sebelum run ini klaim yang bisa dikutip hanyalah "tes
hijau". Run ini mengukur sifat yang memang diklaim tahap A pada 1.024
vektor yang tidak dipakai sebagai codebook, sehingga angka rekonstruksi
dan pemakaian kode bisa dirujuk, bukan hanya dipercaya.

Yang **tidak** diukur: kualitas model. Codebook di sini tidak dilatih; 64
baris diambil dari stream PRNG yang sama sebelum korpus. Tidak ada
k-means, tidak ada klaim bahwa angka ini berlaku untuk codebook hasil
latihan atau untuk data nyata.

## Setup

| Item | Nilai |
|---|---|
| PRNG | SplitMix64, seed `0x5EED0A5100000001` |
| Dimensi | 8 |
| Entri per level | 16 |
| Korpus evaluasi | 1.024 vektor, seragam pada `[-1, 1)` |
| Codebook | 64 baris dari stream yang sama, 16 baris per level |
| Level yang diuji | 1, 2, 4 |
| Hash codebook | `fnv1a64:0x5628dbf9e9bbac60` (FNV-1a atas bit `f32`) |

Korpus dan codebook tidak beririsan: PRNG menggambar 64 baris codebook
lebih dulu, baru 1.024 baris korpus.

## Hasil

MSE adalah jumlah kuadrat selisih per vektor (8 dimensi). Persentil
memakai nearest-rank.

| Level | Mean MSE | Median MSE | p95 MSE | Kode terpakai per level |
|---:|---:|---:|---:|---|
| 1 | 2,116179 | 2,050730 | 3,513546 | 16 |
| 2 | 1,700466 | 1,621512 | 2,823876 | 16, 16 |
| 4 | 1,553998 | 1,504318 | 2,548173 | 16, 16, 16, 16 |

Menambah level menurunkan error pada ketiga statistik, tetapi manfaatnya
mengecil: level 1→2 menurunkan mean MSE 19,6 %, level 2→4 hanya 8,6 %
untuk dua level tambahan. Semua kode terpakai di setiap level, jadi
"16 entri" bukan angka maksimum yang kosong.

Digest kode (FNV-1a 64 atas kode `u32`, baris dipisah) per konfigurasi:

| Level | Digest |
|---:|---|
| 1 | `0x459838521dea5665` |
| 2 | `0x835ac8235ea598d8` |
| 4 | `0xf98a8d4b1689c445` |

## Latensi

Diukur dengan `--timing` pada build `--release`, 20 pass setelah satu
pass pemanasan, 1.024 vektor per pass, konfigurasi 3 level:

- rata-rata 0,283 ms/pass (≈ 0,28 µs per vektor 8 dimensi);
- p95 0,351 ms/pass.

Ini angka satu host dan satu build; ia tidak menggantikan harness Gate 3
dan tidak dipakai untuk klaim apa pun selain "tokenizer ini bukan
bottleneck pada skala ini".

## Determinisme

- `tests/evidence.rs` menjalankan bin dua kali sebagai proses terpisah
  dan membandingkan keluarannya satu sama lain.
- Tes yang sama membandingkan keluaran bin dengan
  `runs/008-ncm-tokenizer/metrics.json` yang di-commit, sehingga berkas
  bukti tidak bisa basi tanpa tes gagal.
- Input finite yang jarak kuadratnya meluap ditolak
  (`VqError::DistanceOverflow`), bukan dipetakan ke kode 0. Sebelum
  diperbaiki, build debug panik pada `debug_assert` sementara build
  release diam-diam mengembalikan kode 0 untuk input yang sama.
- `tests/stability.rs` tetap mengunci kode pada fixture golden
  `crates/jeumpa-ncm/data/golden-tokenizer.txt` lewat tiga proses anak.

## Batas penggunaan

- Bisa: menunjukkan bahwa tokenizer deterministik, bahwa kode di `runs/`
  dapat direproduksi byte demi byte, dan bahwa level tambahan menurunkan
  error rekonstruksi pada codebook acak ber-seed tetap.
- Belum bisa: menyimpulkan kualitas tokenisasi untuk model. Codebook
  belum dilatih, dan tidak ada perbandingan terhadap VQ biasa, k-means,
  atau codec lain.
- Jangan dipakai untuk: klaim kompresi, klaim akurasi model, atau
  keputusan desain NCM selanjutnya. Itu ada di tahap B
  (`runs/009-ncm-baseline/`).

## Cara replay

Selain dua proses di mesin yang sama (`tests/evidence.rs`), keluaran yang
sama juga diperiksa pada rustc 1.88.0 dan pada target `wasm32-wasip1` di
wasmtime; lihat `runs/010-replay-cross/` (tokenizer `match` di ketiga
lingkungan).

```bash
cargo run -q -p jeumpa-ncm --bin tokenizer_evidence > runs/008-ncm-tokenizer/metrics.json
cargo run -q --release -p jeumpa-ncm --bin tokenizer_evidence -- --timing > /dev/null
```
