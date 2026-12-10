# Bukti latensi tahap B — NCM routed versus baseline Gate 1

- Tanggal: 2026-12-07
- Tahap: ADR-0006 tahap B (NCM-2), pelengkap `runs/004-ncm-baseline/`
- Perangkat: CPU x86-64, Linux, build `--release`, host cloud yang sama
  dengan run sebelumnya (2 vCPU, beban bersama)
- Perintah:
  `NCM_RUN_DATE=2026-12-07 cargo run --release -p jeumpa-ncm --example ncm_baseline -- 1337 runs/013-ncm-latency/synthetic/seed-1337 synthetic`
  dan bentuk yang sama dengan `wdbc`
- Bukti: `runs/013-ncm-latency/{synthetic,wdbc}/seed-1337/metrics.json`
- Rancangan yang diikuti: `docs/ncm-stage-b.md` §4 butir 4 dan §6 poin 5

## Kenapa berkas ini ada

`runs/004-ncm-baseline/` mengukur latensi kedua path NCM, tetapi (a)
hanya rata-rata dan p95 per baris, bukan p50/p95 untuk batch penuh dan
satu baris seperti yang diminta §4, dan (b) tidak mengukur baseline Gate 1
di harness yang sama, sehingga "latensi terhadap baseline" tidak punya
angka sebanding. Berkas ini mengisi kedua celah itu.

Model, split, dan konfigurasi **tidak berubah**: berkas ini memakai split
dan model beku yang sama dengan `runs/004-ncm-baseline` seed 1337. Yang ditambahkan
hanya pengukuran waktu; metrik non-latensi identik byte demi byte dengan
`runs/004-ncm-baseline` (diperiksa dengan membandingkan semua field kecuali
`latency`, `session`, `limits`, dan `date`). `runs/004-ncm-baseline` tidak ditimpa.

## Metode

- 50 pengulangan setelah satu pemanasan, `std::hint::black_box` pada hasil
  setiap panggilan supaya kompilator tidak menghapus pekerjaan.
- **Batch**: satu panggilan memproses seluruh test split (120 baris
  sintetis, 57 baris WDBC); waktu adalah total panggilan.
- **Satu baris**: setiap baris dipanggil sendirian 50 kali; persentil
  diambil dari semua sampel.
- **Per baris**: seluruh split dipanggil berulang, waktu dibagi jumlah
  baris.
- **Routed**: coarse head + keputusan exit, lalu fine head hanya bila
  tidak keluar — jalur inference yang benar-benar dipakai.
- **Baseline Gate 1**: `SoftmaxRegression` (logistic pada fitur mentah)
  yang juga dipakai memilih ambang exit pada validation, dieksekusi
  sebagai Rust murni di harness yang sama. Ini bukan eksekutor ONNX
  `runs/006-replay-latency-offline`; angka ONNX tetap dirujuk terpisah di bagian batas.

## Hasil — sintetis (120 baris test, exit rate 0,825)

| Path | p50 per baris (µs) | p95 per baris (µs) | Batch penuh p50/p95 (µs) | Satu baris p50/p95 (µs) |
|---|---:|---:|---:|---:|
| Coarse | 0,758 | 1,384 | — | — |
| Fine | 1,346 | 2,113 | — | — |
| Routed | 0,944 | 0,990 | 115,152 / 121,066 | 0,743 / 2,076 |
| Baseline logistic | 0,047 | 0,048 | 5,684 / 5,780 | 0,075 / 0,078 |

## Hasil — WDBC (57 baris test, exit rate 0,000 pada seed ini)

| Path | p50 per baris (µs) | p95 per baris (µs) | Batch penuh p50/p95 (µs) | Satu baris p50/p95 (µs) |
|---|---:|---:|---:|---:|
| Coarse | 1,896 | 2,808 | — | — |
| Fine | 6,347 | 7,718 | — | — |
| Routed | 8,922 | 10,696 | 480,386 / 585,864 | 7,269 / 10,474 |
| Baseline logistic | 0,078 | 0,122 | 4,484 / 7,049 | 0,120 / 0,189 |

WDBC seed 1337 memilih "tidak pernah keluar" (τ = m = 1,0), jadi routed
sama dengan fine path. Rasio pada tugas ini karena itu mengukur kasus
terburuk early exit, bukan rata-rata 10 seed.

## Yang terbukti

- **NCM tidak lebih murah daripada baseline, bahkan dengan early exit.**
  p50 per baris: 0,944 versus 0,047 µs (sintetis, 20×) dan 8,922 versus
  0,078 µs (WDBC, 114×).
- Pengukuran diulang tiga kali berturut-turut pada host yang sama untuk
  memeriksa kestabilan rasio: sintetis 19,5–25,5×, WDBC 79,2–98,9×.
  Angka absolut bergeser (host berbeban bersama), rasionya tidak.
- Biaya fine path memang lebih besar daripada coarse (1,35 versus 0,76 µs
  sintetis; 6,35 versus 1,90 µs WDBC), jadi early exit menghemat biaya
  relatif terhadap fine path. Tetapi titik awalnya sudah lebih mahal
  daripada baseline, jadi penghematan itu tidak menghasilkan keunggulan.
- Syarat §6 poin 5 ("latensi p95 lebih rendah ≥ 20 % pada metrik
  probabilitas setara") tidak terpenuhi; digabung dengan Brier/NLL yang
  lebih buruk, keputusan berhenti di `runs/004-ncm-baseline` tidak berubah.

## Batas

- Satu host, satu run untuk tabel di atas (tiga run tambahan hanya untuk
  memeriksa rasio). Latensi absolut bukan properti model dan tidak bisa
  dibandingkan lintas mesin.
- Baseline diukur sebagai `SoftmaxRegression::logits` Rust murni, bukan
  eksekutor ONNX Gate 1. Angka ONNX tercatat di
  `runs/006-replay-latency-offline` (linear, batch
  57 baris, p95 0,0136 ms = 0,239 µs/baris; satu baris p95 1,66 µs).
  Perbandingan lintas harness itu hanya indikatif — dan tetap menunjukkan
  baseline lebih murah.
- Hanya seed 1337 per tugas. Latensi tidak diagregasi 10 seed karena
  variasi antar-seed adalah noise host, bukan properti model; metrik
  kualitas tetap dilaporkan 10 seed di `runs/004-ncm-baseline`.
- Angka ini tidak boleh dipakai untuk menyimpulkan NCM secara umum, hanya
  implementasi ini pada dua tugas ini.
