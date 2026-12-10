# Laporan — sapu ukuran codebook (level × entri) pada WDBC

- Tanggal: 2026-12-10
- Tahap: ADR-0006 tahap B, komponen tokenizer (codebook)
- Perintah: `./scripts/codebook-sweep.sh`
- Bukti: `runs/016-codebook-size-sweep/summary.json`,
  `runs/016-codebook-size-sweep/per_seed.json`
- Kode: `train/codebook_sweep.py`, `scripts/codebook-sweep.sh`
- Bergantung pada: `train/codebook.py`, `runs/012-codebook-reconstruction/`

## Pertanyaan

`runs/012-codebook-reconstruction/` mengukur satu ukuran codebook saja
(3 level × 16 entri). Laporan itu tidak bisa menjawab apakah 16 entri
sudah cukup atau 3 level masih berguna. Run ini menyapu 1/2/3 level ×
8/16/32 entri pada dataset yang sama dan mencari titik ketika tambahan
ukuran berhenti membayar.

## Pipeline

Sama persis dengan run 012; tidak ada implementasi kedua. Skrip
mengimpor `train/codebook.py` untuk baca CSV + cek SHA-256, split lima
peran (`SplitManifest`, seed 1337–1346), z-score dari train split, dan
latih residual k-means f32 (`train_codebooks`, 25 iterasi, inisialisasi
deterministik tanpa RNG). Codebook dilatih **hanya pada train split**;
validation, probability-calibration, conformal-calibration, dan test
hanya dipakai mengukur.

Kontrol acak ber-seed dan bentuk sama tetap diukur untuk setiap sel.

Satu catatan desain: residual k-means melatih level 2 pada residual
level 1, jadi prefiks `codebooks[:k]` dari pelatihan 3 level sama dengan
pelatihan k level. Skrip memeriksanya pada seed 1337 dengan 16 entri:
hash 2 level langsung dan hash prefiks 2 level identik
(`d91166b8f508a8e3…a6cc69`). Karena itu setiap sel L*k*-E*m* dibaca
dari satu pelatihan 3 level, bukan pelatihan terpisah.

## Hasil 10 seed — MSE final test

MSE = jumlah kuadrat selisih 30 dimensi per baris, rata-rata atas baris,
dihitung f64 atas nilai f32. R² = 1 − SSE/SST terhadap mean split itu.
Rata-rata ± SD atas 10 seed; test 57 baris.

| Sel | Parameter | MSE test | SD | R² |
|---|---:|---:|---:|---:|
| L1-E8 | 240 | 13,493 | 2,304 | 0,515 |
| L2-E8 | 480 | 9,900 | 1,833 | 0,645 |
| L3-E8 | 720 | 7,647 | 1,444 | 0,726 |
| L1-E16 | 480 | 12,060 | 1,862 | 0,566 |
| L2-E16 | 960 | 8,221 | 1,464 | 0,705 |
| **L3-E16** | **1.440** | **6,212** | **1,147** | **0,777** |
| L1-E32 | 960 | 10,659 | 1,667 | 0,617 |
| L2-E32 | 1.920 | 7,101 | 1,247 | 0,746 |
| L3-E32 | 2.880 | 5,283 | 1,020 | 0,811 |

Baris L3-E16 cocok dengan run 012 (6,212 ± 1,147; R² 0,777), jadi kedua
run memakai pipeline yang sama.

Kontrol acak pada test: 30,28 (L1-E8), 27,65 (L2-E16), 27,31 (L3-E16),
22,97 (L3-E32). Semua sel hasil latihan jauh di bawah kontrol.

## Kapan manfaat berhenti

Tidak ada plateau di dalam grid. Kedua belas langkah (enam langkah
level, enam langkah entri) menurunkan MSE di **10/10 seed**, tanpa satu
pun seed yang memburuk:

| Langkah | ΔMSE | SD selisih | Reduksi relatif | Seed membaik |
|---|---:|---:|---:|---:|
| E8 · L1→L2 | −3,593 | 0,605 | 26,7 % | 10/10 |
| E8 · L2→L3 | −2,253 | 0,440 | 22,8 % | 10/10 |
| E16 · L1→L2 | −3,839 | 0,461 | 32,0 % | 10/10 |
| E16 · L2→L3 | −2,009 | 0,391 | 24,5 % | 10/10 |
| E32 · L1→L2 | −3,558 | 0,503 | 33,5 % | 10/10 |
| E32 · L2→L3 | −1,818 | 0,250 | 25,8 % | 10/10 |
| L1 · E8→E16 | −1,433 | 0,758 | 10,3 % | 10/10 |
| L1 · E16→E32 | −1,401 | 0,349 | 11,6 % | 10/10 |
| L2 · E8→E16 | −1,679 | 0,582 | 16,8 % | 10/10 |
| L2 · E16→E32 | −1,121 | 0,451 | 13,5 % | 10/10 |
| L3 · E8→E16 | −1,434 | 0,400 | 18,6 % | 10/10 |
| L3 · E16→E32 | −0,930 | 0,269 | 15,1 % | 10/10 |

Selisih berpasangan per seed (seed yang sama, split yang sama), bukan
selisih dua rata-rata.

Yang berhenti adalah **imbalan per parameter**, bukan manfaatnya. ΔMSE
dibagi tambahan parameter tiap langkah:

| Langkah | Tambahan parameter | ΔMSE per parameter |
|---|---:|---:|
| E8 · L1→L2 | 240 | 0,01497 |
| E8 · L2→L3 | 240 | 0,00939 |
| E16 · L1→L2 | 480 | 0,00800 |
| E16 · L2→L3 | 480 | 0,00419 |
| L1 · E8→E16 | 240 | 0,00597 |
| L2 · E8→E16 | 480 | 0,00350 |
| L3 · E8→E16 | 720 | 0,00199 |
| E32 · L2→L3 | 960 | 0,00189 |
| L2 · E16→E32 | 960 | 0,00117 |
| L1 · E16→E32 | 480 | 0,00292 |
| L3 · E16→E32 | 1.440 | 0,00065 |

Terendah di grid adalah L3 · E16→E32: 1.440 parameter tambahan untuk
−0,93 MSE, sekitar 23× lebih mahal per parameter daripada langkah
terbaik (E8 · L1→L2). Sebaliknya, **level lebih murah daripada entri**:
L3-E8 memakai 720 parameter dan memberi 7,647, sedangkan L1-E32 memakai
960 parameter dan hanya memberi 10,659.

Jadi untuk codebook 30 dimensi pada data ini, urutan yang dibayar
adalah: tambah level dulu, entri kemudian.

## Jarak overfit

MSE train versus test (rata-rata 10 seed):

| Sel | Train | Test | Jarak |
|---|---:|---:|---:|
| L1-E8 | 12,689 | 13,493 | 0,804 |
| L2-E8 | 8,350 | 9,900 | 1,550 |
| L3-E8 | 5,973 | 7,647 | 1,674 |
| L1-E16 | 9,974 | 12,060 | 2,086 |
| L2-E16 | 5,746 | 8,221 | 2,475 |
| L3-E16 | 3,663 | 6,212 | 2,549 |
| L1-E32 | 7,496 | 10,659 | 3,163 |
| L2-E32 | 3,537 | 7,101 | 3,563 |
| L3-E32 | 1,968 | 5,283 | 3,315 |

Jarak membesar seiring ukuran codebook. Train MSE turun 6,4× dari
L1-E8 ke L3-E32, tetapi test MSE hanya turun 2,6×. Ini alasan kedua
untuk berhenti menambah ukuran, di samping imbalan per parameter.

Entri yang tidak terpakai pada test juga naik: 0–1 (L1-E8) sampai
17–33 dari 96 (L3-E32). Codebook yang lebih besar dari jumlah baris
test yang tersedia tidak bisa dipakai penuh; itu sifat ukuran sampel,
bukan kerusakan entri.

## Tafsir dan batas

- **Bisa:** membandingkan 9 ukuran codebook pada data dan split yang
  sama, dengan selisih berpasangan per seed, dan menunjukkan bahwa
  dalam grid ini manfaat belum berhenti, sementara imbalan per
  parameter turun ~23×.
- **Belum bisa:** menyimpulkan titik henti di luar grid. 4 level, 64
  entri, dimensi lain, atau dataset lain tidak diukur. Kurva bisa
  mendatar atau berbalik di luar 32 entri.
- Rekonstruksi tetap bukan ukuran kelas. Klaim akurasi klasifikasi
  tidak ada di sini, dan status Gate 4 tetap `[ ]`.
- Satu dataset, 569 baris; train 285 dan test 57 baris. SD antar-seed
  1,0–2,3 pada MSE test, jadi selisih kecil antar sel tidak bisa
  dibaca per seed tunggal.
- Kontrol acak bukan pembanding VQ yang disetel.

## Cara replay

```bash
./scripts/codebook-sweep.sh
# sebagian:
SEEDS="1337 1338" OUT=/tmp/sweep ./scripts/codebook-sweep.sh
python3 train/codebook_sweep.py --out /tmp/sweep --seeds 1337
```

Waktu jalan: sekitar 1 menit per seed (10 seed ≈ 11 menit) pada 1 vCPU.
