# Laporan Fase 1 — probability baseline pada data nyata (WDBC)

- Tanggal: 2026-12-03
- Perangkat: CPU x86-64, Linux, `rustc 1.100.1`, tanpa dependensi eksternal
- Dataset: Breast Cancer Wisconsin (Diagnostic), UCI ID 17, **CC BY 4.0**
- Berkas: `data/wdbc/wdbc.csv`, SHA256
  `d2b217a64772ce7bedbcc2cc39bbbc5d3ffe728e637cb25971cd945f208f3d1c`
- Provenance lengkap: `data/wdbc/PROVENANCE.md`
- Config hash: `cdeb9c53cc3d3bda7cb83fcd0838fc0a4f962fb7c52e34d8ca333de0416c5791`
- Hash data yang dibaca program (sebelum standardisasi):
  `1ffc63bdd1de445d2223d894f23dd0a924c60f577ec141cec657d007f4661373`
- Bukti: `runs/002-wdbc-baseline/metrics.json`

## Definisi label

Kolom `diagnosis` dari dataset asli: `M` = malignant → kelas 1, `B` =
benign → kelas 0. Tidak ada relabeling, tidak ada penggabungan kelas.
Distribusinya 357 benign dan 212 malignant. Fitur: 30 pengukuran inti sel
(mean, standard error, worst dari radius, texture, perimeter, area,
smoothness, compactness, concavity, concave points, symmetry, fractal
dimension). Kolom `ID` dibuang karena hanya identifier.

## Split yang tercatat

Lima arah, seed 1337, rasio 0,50 / 0,15 / 0,15 / 0,10 / 0,10, dialokasikan
dengan `SplitManifest::from_ratios` setelah shuffle deterministik:

| Peran | Sampel |
|---|---:|
| train | 285 |
| validation | 85 |
| probability calibration | 85 |
| conformal calibration | 57 |
| final test | 57 |

Standardisasi z-score dihitung **hanya** dari 285 sampel train, lalu
diterapkan ke semua split. Test tidak pernah dipakai untuk memilih model,
temperature, atau threshold.

## Angka

| Metrik | Prior | Logistic | MLP |
|---|---:|---:|---:|
| Accuracy (test) | 0,596 | **0,982** | 0,965 |
| Brier (test) | 0,4834 | **0,0243** | 0,0611 |
| NLL (test) | 0,6765 | **0,0484** | 0,0930 |
| NLL validasi | — | **0,0537** | 0,1428 |
| Parameter | 2 | 62 | 530 |

Model terpilih: **logistic regression** (NLL validasi terendah).
Confusion matrix test (baris = aktual, kolom = prediksi): `[[34, 0], [1, 22]]`
— 34 benign benar, 22 malignant benar, 1 malignant diprediksi benign,
0 benign diprediksi malignant.

Kalibrasi (temperature scaling, fit pada split probability-calibration):

| | Sebelum | Sesudah |
|---|---:|---:|
| NLL | 0,0484 | 0,0291 |
| Brier | 0,0243 | 0,0198 |
| ECE (15 bin equal-width) | 0,0393 | 0,0184 |
| Accuracy | 0,982 | 0,982 |

`T = 0,399` — di bawah 1, artinya kalibrator **mempertajam** probabilitas,
bukan melunakkannya. Itu konsisten dengan regularisasi L2 yang membuat
model ini terlalu ragu, dan berbeda arah dari run sintetis (`T = 1,183`).

Conformal, nominal 0,90, split conformal-calibration 57 sampel:

| Prosedur | Coverage | Rata-rata set | Set kosong | Set tunggal |
|---|---:|---:|---:|---:|
| pada probabilitas terkalibrasi | 0,895 | 0,895 | 6 | 51 |
| pada probabilitas mentah (sensitivitas) | 0,895 | 0,895 | 6 | 51 |

Abstain ambang 0,60: abstention rate 0,000, selective risk 0,0175,
answered accuracy 0,982, 57 dari 57 sampel dijawab.

## Perbandingan dengan baseline sintetis (run 001)

| | 001 sintetis | 002 WDBC |
|---|---|---|
| Sampel | 1.200 (400/kelas) | 569 (357 / 212) |
| Fitur | 4 | 30 |
| Kelas | 3 | 2 |
| Train / val / pcal / ccal / test | 600 / 180 / 180 / 120 / 120 | 285 / 85 / 85 / 57 / 57 |
| Accuracy prior | 0,275 | 0,596 |
| Accuracy logistic | 0,675 | 0,982 |
| Accuracy MLP | 0,625 | 0,965 |
| NLL logistic | 0,7272 | 0,0484 |
| NLL MLP | 0,8577 | 0,0930 |
| Model terpilih | logistic | logistic |
| Temperature | 1,183 (melunakkan) | 0,399 (mempertajam) |
| ECE sebelum → sesudah | 0,0979 → 0,1009 (naik) | 0,0393 → 0,0184 (turun) |
| Coverage conformal (nominal 0,90) | 0,9083 | 0,8947 |
| Rata-rata set conformal | 1,80 | 0,895 |
| Abstention rate | 0,3417 | 0,0000 |

Kesimpulan yang boleh diambil:

1. **Pola pemilihan model sama:** logistic regression mengalahkan MLP di
   kedua dataset. Dua tugas berbeda, hasil yang sama arah: model yang
   lebih kecil tidak otomatis lebih buruk.
2. **Angka mentahnya tidak sebanding.** WDBC jauh lebih mudah (akurasi
   0,982 vs 0,675), dan test-nya hanya 57 sampel — interval kepercayaan
   95% kasar untuk akurasi itu sekitar ±3,5 poin persen. Tugas sintetis
   dipakai untuk memverifikasi pipeline, bukan untuk memperkirakan
   performa domain.
3. **Kalibrasi bergantung data.** Di data sintetis temperature scaling
   tidak memperbaiki ECE; di WDBC ECE turun 0,039 → 0,018 dan NLL turun
   40%. Arah temperature yang berlawanan menunjukkan kepercayaan model
   awal berbeda, bukan bahwa satu metode lebih unggul.
4. **Conformal paling rapuh untuk model yang sangat tajam.** Dengan 57
   sampel test, 6 prediction set kosong (tidak ada label yang lolos
   ambang) dan 51 set tunggal. Sensitivitas pada probabilitas mentah
   menghasilkan angka identik, jadi ini bukan efek temperature scaling,
   melainkan perilaku skor `1 - p_true` pada model yang sangat yakin
   dengan sampel kalibrasi kecil.
5. **Set kosong belum terhubung ke abstain.** Policy abstain saat ini
   hanya melihat `max_prob`, jadi ia menjawab semua 57 sampel walaupun 6
   di antaranya punya set konformal kosong. Ini celah Gate 2 yang
   terukur, bukan sesuatu yang bisa disembunyikan.

## Lulus gate?

- [x] Gate 1 pada dataset nyata: label, lisensi, revision, hash, split,
      seed, config hash, dan metrik tercatat; test tidak dipakai untuk
      tuning.
- [ ] Gate 2: reliability bins belum disimpan, OOD/unbound belum ada,
      dan set conformal kosong belum masuk policy abstain.

## Yang belum diukur

- Varians antar-seed dan interval kepercayaan formal (bootstrap).
- Reliability diagram tersimpan sebagai artefak.
- OOD/unbound dan error analysis per subgroup.
- Latency dan peak RAM.
- Kinerja di luar WDBC; dataset ini benchmark diagnostik publik, bukan
  target deployment klinis.

## Batas penggunaan

- Bisa: menunjukkan pipeline Fase 1 berjalan pada data pihak ketiga
  berlisensi jelas dengan split dan hash yang dapat direplay.
- Belum bisa: menyimpulkan kualitas model untuk penggunaan klinis atau
  domain lain.
- Jangan dipakai untuk: keputusan medis, keputusan high-stakes, atau
  uang nyata.
