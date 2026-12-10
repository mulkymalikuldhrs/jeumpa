# Laporan — apakah informasi kelas bertahan setelah tokenisasi

- Tanggal: 2026-12-10
- Tahap: ADR-0006 tahap B, pertanyaan tokenizer
- Perintah: `./scripts/tokenization-probe.sh`
- Bukti: `runs/017-tokenization-probe/summary.json`
- Kode: `crates/jeumpa-ncm/examples/tokenization_probe.rs`,
  `scripts/tokenization-probe.sh`

## Pertanyaan

`runs/012-codebook-reconstruction/` dan `runs/016-codebook-size-sweep/`
mengukur seberapa baik codebook merekonstruksi fitur. Keduanya mencatat
batas yang sama: rekonstruksi yang baik tidak membuktikan kelas masih
terpisah. Run ini menjawab pertanyaan itu secara langsung.

## Protokol

WDBC, split lima peran yang sama dengan Gate 1 (seed 1337–1346), z-score
dari train split saja, codebook dilatih pada train split saja dengan
`jeumpa_ncm::train_codebooks`, dan tokenisasi memakai `ResidualVq` Rust
(`quantize` = encode lalu decode).

Dua input untuk classifier yang **sama** (softmax regression, lr 0,5,
600 epoch, l2 1e-3, seed = seed split):

1. **Baseline:** 30 fitur terstandardisasi.
2. **Token:** 30 fitur yang sama setelah rekonstruksi codebook, yaitu
   yang benar-benar dilihat predictor tahap B.

Keduanya dievaluasi pada final test split yang sama, 57 baris. Tidak ada
kalibrasi, conformal, atau pemilihan model, jadi angkanya keluaran
softmax mentah.

Sembilan sel diukur: 1/2/3 level × 8/16/32 entri. Sel k level memakai
prefiks k level dari codebook 3 level, yang identik dengan melatih k
level (dibuktikan di `runs/016-codebook-size-sweep/`).

## Hasil 10 seed

Akurasi dan NLL final test, rata-rata ± SD atas 10 seed.

| Input | Parameter codebook | Akurasi | Akurasi bertahan | Δ akurasi | NLL | Δ NLL | Brier |
|---|---:|---:|---:|---:|---:|---:|---:|
| Fitur asli | — | **0,9649 ± 0,0304** | 1,000 | — | **0,1189 ± 0,0681** | — | 0,0555 |
| L1-E8 | 240 | 0,9193 ± 0,0491 | 0,953 | −0,0456 | 0,2249 | +0,1060 | 0,1245 |
| L2-E8 | 480 | 0,9193 ± 0,0465 | 0,953 | −0,0456 | 0,1930 | +0,0741 | 0,1142 |
| L3-E8 | 720 | 0,9298 ± 0,0360 | 0,964 | −0,0351 | 0,1754 | +0,0565 | 0,0977 |
| L1-E16 | 480 | 0,9211 ± 0,0306 | 0,955 | −0,0439 | 0,2324 | +0,1135 | 0,1238 |
| L2-E16 | 960 | 0,9316 ± 0,0277 | 0,965 | −0,0333 | 0,1815 | +0,0626 | 0,1040 |
| L3-E16 | 1.440 | 0,9474 ± 0,0384 | 0,982 | −0,0175 | 0,1892 | +0,0703 | 0,0911 |
| L1-E32 | 960 | 0,9263 ± 0,0302 | 0,960 | −0,0386 | 0,2207 | +0,1018 | 0,1042 |
| L2-E32 | 1.920 | 0,9491 ± 0,0183 | 0,984 | −0,0158 | 0,2092 | +0,0903 | 0,0907 |
| L3-E32 | 2.880 | 0,9509 ± 0,0291 | 0,985 | −0,0140 | 0,2013 | +0,0824 | 0,0826 |

Lantai tanpa fitur: classifier mayoritas mencapai 0,6333 pada test.
Jadi akurasi 0,95 setelah tokenisasi bukan efek ketidakseimbangan kelas.

Selisih berpasangan per seed (token minus fitur asli):

| Sel | Δ akurasi (SD) | Seed akurasi turun | Seed akurasi naik |
|---|---:|---:|---:|
| L1-E8 | −0,0456 (0,0378) | 8/10 | 0 |
| L2-E8 | −0,0456 (0,0361) | 9/10 | 0 |
| L3-E8 | −0,0351 (0,0415) | 7/10 | 2 |
| L1-E16 | −0,0439 (0,0239) | 9/10 | 0 |
| L2-E16 | −0,0333 (0,0346) | 9/10 | 1 |
| L3-E16 | −0,0175 (0,0408) | 6/10 | 2 |
| L1-E32 | −0,0386 (0,0340) | 8/10 | 1 |
| L2-E32 | −0,0158 (0,0241) | 7/10 | 2 |
| L3-E32 | −0,0140 (0,0302) | 7/10 | 2 |

## Tafsir

**Informasi kelas sebagian besar bertahan, tetapi kualitas
probabilitasnya tidak.**

- Pada codebook terbesar yang diukur (L3-E32), akurasi bertahan 0,985:
  0,9509 versus 0,9649. Selisih 1,4 poin persen setara sekitar 0,8 baris
  dari 57. Error naik dari 3,5 % ke 4,9 %.
- Selisih akurasi itu **tidak terpisah dari noise seed**: SD selisih
  berpasangan 0,0302 lebih besar dari nilainya (0,0140), dan 2 dari 10
  seed justru lebih baik setelah tokenisasi. Jadi untuk akurasi, hasil
  yang sah adalah "hampir sama", bukan "turun".
- NLL dan Brier memburuk di semua sel, dan arahnya konsisten: NLL 0,119
  menjadi 0,176–0,232, Brier 0,056 menjadi 0,083–0,125. Rasio terbaik
  (L3-E16, Δ NLL +0,070) masih membuat NLL naik ~59 %. Ini bukan noise
  kecil: gejalanya sama di 9 sel.
- Artinya tokenisasi mempertahankan pemisahan kelas yang cukup untuk
  argmax, tetapi membuat keyakinan model terlalu datar atau salah
  kalibrasi. Untuk mesin yang memutuskan lewat probabilitas, itu kerugian
  nyata, bukan detail.
- Makin besar codebook, makin kecil kerugiannya: Δ akurasi −4,6 poin pada
  8 entri, −1,4 poin pada 32 entri; Brier 0,125 pada L1-E8 dan 0,083 pada
  L3-E32. Ini sejalan dengan `runs/016-codebook-size-sweep/`: kualitas
  rekonstruksi naik, sisa informasi kelas ikut naik.
- Hubungan dengan tahap B: predictor tahap B bukan classifier pada fitur
  rekonstruksi, jadi angka ini **tidak** membatalkan hasil negatif
  `runs/004-ncm-baseline/`. Yang ditunjukkan: tokenizer bukan penyebab
  utama kegagalan, karena kelas masih terbaca pada 0,95. Kegagalan tahap B
  tetap ada di langkah memakai token untuk memprediksi, ditambah kerugian
  probabilitas yang diukur di sini.

## Batas

- Satu dataset, WDBC, 569 baris; train 285 dan final test 57 baris. SD
  akurasi antar-seed 0,03, jadi selisih di bawah ~0,03 tidak terbaca.
- Hanya softmax regression yang diuji. Classifier lain bisa memakai token
  yang sama dengan hasil berbeda.
- Rekonstruksi di sini satu langkah VQ pada fitur terstandardisasi, bukan
  predictor NCM tahap B, dan tanpa kalibrasi atau conformal.
- Input token adalah vektor rekonstruksi, bukan indeks kode. Probe dengan
  indeks kode saja (tanpa nilai rekonstruksi) belum diukur.
- Status Gate 4 tetap `[ ]`. Run ini mengukur tokenizer, bukan model.

## Cara replay

```bash
./scripts/tokenization-probe.sh
# atau langsung:
cargo run --release -p jeumpa-ncm --example tokenization_probe -- runs/017-tokenization-probe
```

Waktu jalan: sekitar 3 detik untuk 10 seed × 9 sel (release build).
