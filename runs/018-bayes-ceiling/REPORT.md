# 018 · Batas akurasi tugas sintetis

Pertanyaan: bisakah akurasi tugas sintetis Fase 1 naik ke pita 80–99,9%?

Jawaban singkat: tidak, tanpa mengubah data. Batas tertingginya 0,7165 dan
model sudah berada di batas itu.

## Cara ukur

`python3 train/bayes_ceiling.py` (pustaka standar, seed tetap, 200.000
sampel per titik, galat baku sekitar 0,001).

Untuk tiga pusat Gaussian dengan noise unit-variance dan prior sama,
pengklasifikasi Bayes adalah aturan pusat terdekat. Akurasinya bisa
dihitung tanpa melatih model, dan tidak ada model lain yang bisa
melewatinya.

## Hasil

| Pemisahan pusat | Akurasi tertinggi |
|---|---:|
| 1,00× (tugas sekarang) | 0,7165 |
| 1,25× | 0,7940 |
| 1,40× | 0,8339 |
| 1,50× | 0,8573 |
| 1,75× | 0,9070 |
| 2,00× | 0,9413 |

Model terpilih pada 10 seed rata-rata 0,7175 (`runs/004-seed-sweep/`).
Selisihnya +0,0010, lebih kecil dari galat baku Monte Carlo, jadi model
sudah menyentuh batas. Tidak ada latihan, arsitektur, atau kalibrasi yang
bisa menaikkannya.

## Konsekuensi

- Pita 80% baru tercapai bila pemisahan pusat dinaikkan sekitar 1,3×;
  0,94 bila 2×. Itu dataset baru dengan label baru, bukan model yang
  lebih baik.
- Tugas sintetis ini tetap dipakai sebagai pemeriksaan pipeline, bukan
  tolok ukur akurasi. Tugas data nyata (WDBC) memberi 0,9667 rata-rata
  10 seed, di dalam pita 80–99,9%.

## Batas

- Ini batas teoretis generator, bukan hasil latihan.
- Baris skala lain hanya berlaku bila noise tetap unit-variance dan pusat
  diskalakan; datasetnya belum dipin.
- Belum ada pengukuran untuk generator dengan noise berbeda per fitur.
