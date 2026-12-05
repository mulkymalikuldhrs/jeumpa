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

> **Status klaim (2026-12-03):** angka di laporan ini satu seed (1337) dan
> satu split. Sweep 10 seed (`runs/004-seed-sweep/`) mengubah dua
> kesimpulan di bawah: validasi memilih logistic 6/10 dan MLP 4/10 dengan
> akurasi rata-rata sama (0,9649), dan ECE sesudah kalibrasi rata-rata
> 0,0386 — naik dari 0,0365, bukan turun. Coverage 0,7895–0,9825 dengan
> 0–11 set kosong per split. Klaim di bawah berlaku untuk split ini saja.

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

Abstain (policy Gate 2): jawab hanya bila `max_prob ≥ 0,60` **dan**
prediction set conformal tidak kosong. Hasil: 6 abstain dari 57 (0,1053),
semuanya karena set kosong; selective risk 0,0000 dan answered accuracy
1,0000 pada 51 sampel yang dijawab. Sebagai pembanding, policy lama yang
hanya melihat `max_prob` menjawab 57/57 dengan selective risk 0,0175 —
satu-satunya error test ada di salah satu set kosong, jadi policy baru
menghapus error itu dengan menabstainkan enam sampel.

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
| Abstention rate (set kosong = abstain) | 0,3417 | 0,1053 |

Kesimpulan yang boleh diambil:

1. **Logistic unggul pada NLL, tetapi tidak selalu terpilih.** Pada run
   ini logistic mengalahkan MLP di kedua dataset. Sweep 10 seed
   (`runs/004-seed-sweep/`) mempertahankan arah NLL itu (sintetis 9/10
   seed, WDBC rata-rata 0,1189 vs 0,1846) tetapi validasi WDBC memilih
   MLP di 4/10 seed dan akurasi rata-rata kedua arsitektur sama
   (0,9649). Arah yang boleh diklaim: model lebih kecil tidak otomatis
   lebih buruk, dan pada tugas ini keunggulan logistic ada di NLL.
2. **Angka mentahnya tidak sebanding.** WDBC jauh lebih mudah (akurasi
   0,982 vs 0,675), dan test-nya hanya 57 sampel — interval kepercayaan
   95% kasar untuk akurasi itu sekitar ±3,5 poin persen. Tugas sintetis
   dipakai untuk memverifikasi pipeline, bukan untuk memperkirakan
   performa domain.
3. **Kalibrasi bergantung data.** Di data sintetis temperature scaling
   tidak memperbaiki ECE; di WDBC ECE turun 0,039 → 0,018 dan NLL turun
   40%. Pada 10 seed, penurunan ECE ini adalah satu dari tiga seed:
   rata-rata ECE justru naik (0,0365 → 0,0386), sementara NLL turun di
   7/10 seed. Arah temperature yang berlawanan menunjukkan kepercayaan model
   awal berbeda, bukan bahwa satu metode lebih unggul.
4. **Conformal paling rapuh untuk model yang sangat tajam.** Dengan 57
   sampel test, 6 prediction set kosong (tidak ada label yang lolos
   ambang) dan 51 set tunggal. Sensitivitas pada probabilitas mentah
   menghasilkan angka identik, jadi ini bukan efek temperature scaling,
   melainkan perilaku skor `1 - p_true` pada model yang sangat yakin
   dengan sampel kalibrasi kecil.
5. **Set kosong sekarang terhubung ke abstain.** Policy menjawab hanya
   bila set conformal tidak kosong, jadi 6 sampel WDBC yang setnya kosong
   tidak dijawab dan dihitung terpisah (`abstained_empty_set`). Policy
   lama (`max_prob` saja) tetap dilaporkan di `metrics.json` sebagai
   pembanding: 57/57 dijawab, selective risk 0,0175.

## Gate 2 — reliability bins dan OOD/unbound

Reliability bins kini tersimpan di `metrics.json` (15 bin equal-width,
sebelum dan sesudah kalibrasi): index, batas bawah/atas, count, mean
confidence, dan accuracy per bin. Jumlah `count` per kondisi = 57, sama
dengan jumlah sampel test. Pada test WDBC hampir semua sampel masuk bin
keyakinan tertinggi, jadi ECE 0,0184 ditopang oleh sedikit bin berisi;
itu keterbatasan resolusi bin, bukan kelebihan.

OOD/unbound diukur dengan dua detektor sederhana. Ambang ditetapkan pada
split validation, target false-positive 0,05 (5 dari 85 sampel ter-flag
untuk kedua detektor), lalu diukur pada test (false positive) dan pada
satu kohort eksternal nyata (false negative): **WDBC Prognostic** (UCI ID
16, CC BY 4.0) di `data/wdbc-prognostic/` — 30 fitur inti sel yang sama,
pasien dan endpoint berbeda.

Kedua dataset berasal dari basis gambar yang sama: 156 dari 198 baris
prognostik mengulang vektor fitur WDBC persis. Baris itu dibuang saat
evaluasi (bukan dari berkasnya), menyisakan **42 kasus** yang tidak ada di
WDBC. Rincian, hash, dan aturan pembuangan: `data/wdbc-prognostic/PROVENANCE.md`.

| Set | `1 - max_prob` | RMS fitur terstandardisasi |
|---|---:|---:|
| test (in-distribution, 57) | 6 ter-flag → FPR 0,105 | 4 ter-flag → FPR 0,070 |
| WDBC Prognostic, 42 kasus tak terlihat | deteksi 2/42, FN 40 → FNR 0,952 | deteksi 6/42, FN 36 → FNR 0,857 |

Temuan yang penting: **pada pergeseran distribusi nyata, kedua detektor
hampir buta.** Detektor confidence menandai 2 dari 42 kasus eksternal,
detektor jarak fitur 6 dari 42 — jauh di bawah 57/57 dan 16/57 yang
dicapai pada set sintetis (+3 SD dan kolom diacak) yang digantikan di
sini. Set sintetis menguji kerusakan struktural ekstrem; kohort nyata
dengan fitur, satuan, dan modalitas yang sama hanya bergeser halus,
sehingga `1 - max_prob` dan RMS z-score tidak memisahkannya dari test.
Dengan ambang yang sama, FPR pada test tetap 0,105 dan 0,070 — keduanya
di atas target 0,05.

Batas: set eksternal hanya 42 kasus (satu kasus = 2,4 poin FNR), dan
bukan sampel acak kohort prognostik karena ia adalah sisa setelah baris
duplikat dibuang. Fitur dan modalitasnya identik dengan WDBC, jadi ini
mengukur covariate shift dalam satu ruang fitur, bukan modalitas baru.
Ini bukti bahwa detektor bekerja pada data eksternal nyata — dan bukti
bahwa keduanya belum cukup.

## Lulus gate?

- [x] Gate 1 pada dataset nyata: label, lisensi, revision, hash, split,
      seed, config hash, dan metrik tercatat; test tidak dipakai untuk
      tuning.
- [x] Gate 2 dengan batas: reliability bins tersimpan, OOD/unbound
      diukur pada kohort eksternal nyata (FP pada test, FN pada 42 kasus
      WDBC Prognostic), policy abstain memperlakukan set kosong sebagai
      abstain, asumsi dan limit dinyatakan.
- [ ] Detektor OOD masih lemah pada pergeseran nyata: FNR 0,952 dan
      0,857. Perbaikan detektor atau data OOD dari modalitas lain belum
      diukur.

## Yang belum diukur

- Interval kepercayaan formal (bootstrap): varians antar-seed sudah
  diukur di `runs/004-seed-sweep/`, tetapi rentang min–maks bukan CI.
- Reliability diagram sebagai gambar (bin dan count sudah tersimpan).
- Error analysis per subgroup.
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
