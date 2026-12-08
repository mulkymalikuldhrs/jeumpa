# Laporan Fase 1 — sweep 10 seed (sintetis dan WDBC)

- Tanggal: 2026-12-03
- Git SHA: worktree (perubahan belum di-commit saat run)
- Perangkat: CPU x86-64, Linux, `rustc 1.100.1`, tanpa dependensi eksternal
- Perintah: `./scripts/seed-sweep.sh` (seed `1337`–`1346`, 10 seed)
- Bukti: `runs/004-seed-sweep/summary.json` dan
  `runs/004-seed-sweep/<tugas>/seed-<seed>/metrics.json` (20 berkas)
- Agregasi: `train/seed_sweep.py` (stdlib saja; bootstrap dan Wilson)

## Mengapa run ini ada

Run 001 (sintetis) dan run 002 (WDBC) masing-masing hanya memakai satu
seed/split, jadi angka di kedua laporan itu adalah satu sampel dari
distribusi hasil, bukan estimasi. Run ini mengulang **seluruh** pipeline
Fase 1 untuk setiap seed — pembangkitan data sintetis atau pemuatan WDBC,
split lima arah, fitting logistic dan MLP, pemilihan model pada validation
berdasarkan NLL, temperature scaling pada split probability-calibration,
conformal pada split conformal-calibration, lalu evaluasi sekali pada
final test — sehingga variance antar-split terukur, bukan diasumsikan.

Tidak ada logika model, metrik, kalibrasi, conformal, atau kebijakan
abstain yang diubah. Satu-satunya perubahan kode: kedua contoh menerima
seed dan direktori keluaran dari argumen (default tetap `1337` dan
direktori run 001/002). Dijalankan tanpa argumen, keduanya menghasilkan
`metrics.json`/`model.json` yang **byte-identik** dengan berkas yang
sudah di-commit (`git status` bersih setelah replay) — jadi run 001 dan
002 tetap dapat direplay.

Catatan data: pada tugas sintetis, tiap seed membangkitkan datasetnya
sendiri, jadi SHA256 dataset berbeda per seed dan tercatat di
`metrics.json` masing-masing; pusat kelas, noise, dan jumlah sampel
identik. WDBC tetap satu berkas (`csv_sha256`
`d2b217a64772ce7bedbcc2cc39bbbc5d3ffe728e637cb25971cd945f208f3d1c`),
hanya split yang berubah.

## Hasil — tugas sintetis (3 kelas, 120 sampel test per seed)

Model terpilih pada validation: **logistic regression di 10/10 seed**.
Angka "model terpilih" karena itu sama dengan angka logistic.

| Metrik (test) | Rata-rata | Min | Maks | Rentang | Seed 1337 (run 001) |
|---|---:|---:|---:|---:|---:|
| Accuracy | 0,7175 | 0,6250 | 0,8167 | 0,1917 | 0,6750 |
| NLL | 0,6709 | 0,5497 | 0,7896 | 0,2399 | 0,7272 |
| Brier | 0,3951 | 0,3118 | 0,4535 | 0,1416 | 0,4362 |
| ECE sebelum kalibrasi | 0,0986 | 0,0641 | 0,1217 | 0,0576 | 0,0979 |
| ECE sesudah kalibrasi | 0,1026 | 0,0745 | 0,1348 | 0,0603 | 0,1009 |
| Coverage conformal (nominal 0,90) | 0,8967 | 0,8333 | 0,9333 | 0,1000 | 0,9083 |
| Rata-rata ukuran set | 1,615 | 1,342 | 1,825 | 0,483 | 1,800 |
| Set kosong | 0 | 0 | 0 | 0 | 0 |
| Abstention rate | 0,2875 | 0,2167 | 0,3667 | 0,1500 | 0,3417 |
| Selective risk | 0,2069 | 0,1277 | 0,2716 | 0,1439 | 0,2278 |
| Answered accuracy | 0,7931 | 0,7284 | 0,8723 | 0,1439 | 0,7722 |
| Temperature | 1,039 | 0,847 | 1,187 | 0,340 | 1,183 |

Pembanding antar-arsitektur (bukan model terpilih, keduanya diukur pada
test yang sama):

| Model | Accuracy rata-rata (min–maks) | NLL rata-rata (min–maks) |
|---|---|---|
| Logistic regression | 0,7175 (0,6250–0,8167) | 0,6709 (0,5497–0,7896) |
| MLP `[4,16,3]` | 0,6833 (0,6250–0,7583) | 0,7716 (0,6209–0,9173) |

## Hasil — WDBC (biner, 57 sampel test per seed)

Model terpilih pada validation: **logistic regression 6/10, MLP 4/10**.
Baris "model terpilih" karena itu mencampur dua arsitektur; baris
per-arsitektur di bawahnya yang sebanding.

| Metrik (test) | Rata-rata | Min | Maks | Rentang | Seed 1337 (run 002) |
|---|---:|---:|---:|---:|---:|
| Accuracy | 0,9667 | 0,9123 | 1,0000 | 0,0877 | 0,9825 |
| NLL | 0,1459 | 0,0075 | 0,3481 | 0,3405 | 0,0484 |
| Brier | 0,0565 | 0,0012 | 0,1397 | 0,1385 | 0,0243 |
| ECE sebelum kalibrasi | 0,0365 | 0,0072 | 0,0732 | 0,0660 | 0,0393 |
| ECE sesudah kalibrasi | 0,0386 | 0,0053 | 0,0660 | 0,0607 | 0,0184 |
| Coverage conformal (nominal 0,90) | 0,9158 | 0,7895 | 0,9825 | 0,1930 | 0,8947 |
| Rata-rata ukuran set | 0,935 | 0,807 | 1,000 | 0,193 | 0,895 |
| Set kosong | 3,7 | 0 | 11 | 11 | 6 |
| Abstention rate | 0,0649 | 0,0000 | 0,1930 | 0,1930 | 0,1053 |
| Selective risk | 0,0202 | 0,0000 | 0,0526 | 0,0526 | 0,0000 |
| Answered accuracy | 0,9798 | 0,9474 | 1,0000 | 0,0526 | 1,0000 |
| Temperature | 1,672 | 0,399 | 3,341 | 2,941 | 0,399 |

Dua dari sepuluh seed memberi coverage di bawah nominal 0,90 (0,8947
dan 0,7895); seed terburuk punya 11 set kosong dari 57 sampel.

| Model | Accuracy rata-rata (min–maks) | NLL rata-rata (min–maks) |
|---|---|---|
| Logistic regression | 0,9649 (0,8947–1,0000) | 0,1189 (0,0075–0,1973) |
| MLP `[30,16,2]` | 0,9649 (0,9123–1,0000) | 0,1846 (0,0006–0,3481) |

### Kebijakan abstain: set kosong dan ambang, per seed

Policy `jeumpa_decide::abstain::evaluate_with_prediction_sets` menjawab
hanya bila prediction set conformal **tidak kosong** dan `max_prob ≥ 0,60`;
set kosong selalu abstain dan dihitung terpisah. Tabel ini membaca bagian
`abstain` di tiap `seed-*/metrics.json`.

| Seed | Set kosong | Abstain | Dari set kosong | Dari ambang | Selective risk | Answered accuracy | Risk `max_prob` saja |
|---:|---:|---:|---:|---:|---:|---:|---:|
| 1337 | 6 | 6 | 6 | 0 | 0,0000 | 1,0000 | 0,0175 |
| 1338 | 1 | 1 | 1 | 0 | 0,0000 | 1,0000 | 0,0000 |
| 1339 | 11 | 11 | 11 | 0 | 0,0217 | 0,9783 | 0,0877 |
| 1340 | 4 | 4 | 4 | 0 | 0,0189 | 0,9811 | 0,0357 |
| 1341 | 0 | 0 | 0 | 0 | 0,0526 | 0,9474 | 0,0526 |
| 1342 | 5 | 5 | 5 | 0 | 0,0000 | 1,0000 | 0,0000 |
| 1343 | 2 | 2 | 2 | 0 | 0,0364 | 0,9636 | 0,0351 |
| 1344 | 4 | 4 | 4 | 0 | 0,0189 | 0,9811 | 0,0182 |
| 1345 | 0 | 0 | 0 | 0 | 0,0351 | 0,9649 | 0,0351 |
| 1346 | 4 | 4 | 4 | 0 | 0,0189 | 0,9811 | 0,0175 |
| **Rata-rata** | **3,7** | **3,7** | **3,7** | **0** | **0,0202** | **0,9798** | **0,0300** |
| Rentang | 0–11 | 0–11 | 0–11 | 0 | 0,0000–0,0526 | 0,9474–1,0000 | 0,0000–0,0877 |

37 dari 570 sampel test (6,5 %) menjadi abstain di 10 seed, dan **semua**
abstain berasal dari set kosong: ambang `max_prob` 0,60 tidak pernah
menjadi alasan tunggal pada WDBC, karena set kosong sudah menangkap
sampel yang paling tidak yakin. Selective risk rata-rata turun dari
0,0300 (`max_prob` saja, 56–57 sampel dijawab per seed) menjadi 0,0202
(51–57 dijawab), dengan akurasi pada sampel yang dijawab 0,9798.

Klaim yang tidak boleh diambil: pada seed 1341 dan 1345 policy gabungan
memberi risk yang sama dengan `max_prob` saja, dan pada 1343 sedikit lebih
buruk (0,0364 vs 0,0351) — dengan 57 sampel, satu kesalahan = 1,75 poin.
Jadi set kosong memperbaiki selective risk **rata-rata**, bukan di setiap
split.

### OOD eksternal: 42 kasus WDBC Prognostic

Ambang detektor tetap ditetapkan pada split validation (target FPR 0,05),
lalu false-positive diukur pada test dan false-negative pada kohort
eksternal nyata: WDBC Prognostic (UCI ID 16, CC BY 4.0), 30 fitur inti
sel yang sama. Karena 156 dari 198 baris prognostik mengulang vektor fitur
WDBC, baris itu dibuang saat evaluasi dan tersisa 42 kasus di setiap seed.

| Seed | FPR `1 - max_prob` | FPR RMS | Deteksi eksternal `1 - max_prob` | Deteksi eksternal RMS |
|---:|---:|---:|---:|---:|
| 1337 | 0,105 | 0,070 | 2/42 | 6/42 |
| 1338 | 0,000 | 0,070 | 2/42 | 8/42 |
| 1339 | 0,140 | 0,035 | 2/42 | 5/42 |
| 1340 | 0,035 | 0,123 | 1/42 | 5/42 |
| 1341 | 0,000 | 0,035 | 1/42 | 5/42 |
| 1342 | 0,000 | 0,018 | 1/42 | 5/42 |
| 1343 | 0,000 | 0,140 | 0/42 | 10/42 |
| 1344 | 0,053 | 0,123 | 0/42 | 11/42 |
| 1345 | 0,070 | 0,035 | 2/42 | 3/42 |
| 1346 | 0,053 | 0,000 | 1/42 | 2/42 |
| **Rata-rata** | **0,046** | **0,065** | **0,029** | **0,143** |
| Rentang | 0,000–0,140 | 0,000–0,140 | 0,000–0,048 | 0,048–0,262 |

Kedua detektor melewatkan hampir semua kasus eksternal: FNR rata-rata
0,971 untuk `1 - max_prob` dan 0,857 untuk RMS fitur. Ini kebalikan dari
hasil set sintetis yang digantikan (57/57 dan 16/57 pada dua kondisi),
dan menunjukkan bahwa kerusakan struktural ekstrem mudah dideteksi
sementara covariate shift nyata dalam skema fitur yang sama hampir tidak.

## Varians antar-seed

`train/seed_sweep.py` menulis `variance`, `std`, dan `stderr` (sd/√n) per
metrik ke `summary.json`. Semua angka di sini adalah **varians populasi
atas 10 seed yang dijalankan**, bukan estimasi populasi luas; `stderr`
bukan interval kepercayaan — interval formal ada di bagian berikutnya.

| Metrik (test) | Sintetis rata-rata | Varians | SD | WDBC rata-rata | Varians | SD |
|---|---:|---:|---:|---:|---:|---:|
| Accuracy | 0,7175 | 0,00288 | 0,0537 | 0,9667 | 0,00064 | 0,0254 |
| NLL | 0,6709 | 0,00575 | 0,0758 | 0,1459 | 0,00931 | 0,0965 |
| ECE sebelum kalibrasi | 0,0986 | 0,00030 | 0,0174 | 0,0365 | 0,00026 | 0,0161 |
| ECE sesudah kalibrasi | 0,1026 | 0,00027 | 0,0165 | 0,0386 | 0,00024 | 0,0156 |
| Coverage conformal (nominal 0,90) | 0,8967 | 0,00103 | 0,0321 | 0,9158 | 0,00245 | 0,0495 |
| Rata-rata ukuran set | 1,615 | 0,01841 | 0,1357 | 0,9351 | 0,00302 | 0,0549 |

`stderr` untuk akurasi 0,0170 (sintetis) dan 0,0080 (WDBC); untuk NLL
0,0240 dan 0,0305; untuk ECE sesudah kalibrasi 0,0052 dan 0,0049; untuk
coverage 0,0102 dan 0,0157.

Yang bisa dan tidak bisa disimpulkan dari sebaran ini:

1. **Akurasi satu seed bisa menyesatkan ke dua arah.** Pada sintetis SD
   0,0537 berarti seed 1337 (0,6750) hanya 0,79 SD di bawah rata-rata —
   tampak pas, tetapi rentang 0,6250–0,8167 menunjukkan satu split bisa
   membuat tugas ini terlihat 9 poin lebih sulit. Pada WDBC SD 0,0254
   dengan test 57 sampel: satu prediksi salah = 1,75 poin, jadi
   perbedaan akurasi antar-model di bawah ~0,016 (2 stderr) tidak bisa
   dibedakan dari noise.
2. **NLL paling tidak stabil di WDBC.** SD 0,0965 hampir sama besar
   dengan rata-ratanya (0,1459), karena rentangnya 0,0075–0,3481.
   Kesimpulan "logistic lebih rendah NLL" hanya aman karena diukur pada
   test yang sama per seed, bukan karena angka absolutnya sempit.
3. **Perubahan ECE akibat kalibrasi lebih kecil dari variansnya.** Rata-rata
   ECE berubah +0,0041 (sintetis) dan +0,0022 (WDBC), sedangkan SD
   antar-seed 0,0165 dan 0,0156 — perubahan itu 0,25 dan 0,14 SD. Arah
   kalibrasi tidak bisa disimpulkan dari satu split, dan bahkan rata-rata
   10 seed tidak memberi arah yang berarti pada metrik ini.
4. **Coverage konsisten dengan nominal 0,90 hanya dalam batas noise.**
   Sintetis 0,8967 ± 0,0321 dan WDBC 0,9158 ± 0,0495; nominal 0,90 berada
   di dalam satu SD pada keduanya, tetapi satu SD-nya sendiri selebar
   6,4 dan 9,9 poin persentase.
5. **Dengan n = 10, selisih rata-rata di bawah ~2 stderr tidak bisa
dibedakan dari noise** (akurasi: 0,034 sintetis, 0,016 WDBC; coverage:
0,020 dan 0,031). Ini alasan angka-angka di laporan ini ditulis sebagai
rata-rata ± SD, bukan sebagai satu nilai.

## Interval kepercayaan 95 %

`train/seed_sweep.py` menulis blok `confidence_intervals` per tugas ke
`summary.json`. Metodenya **percentile bootstrap atas 10 seed** (10.000
resampel, PRNG dengan seed tetap sehingga hasilnya replayable), dengan
**seed — yaitu split — sebagai unit resampling**: setiap seed mengulang
seluruh pipeline, dan tidak ada sampel test yang independen antar-seed
(split WDBC bahkan memakai ulang baris yang sama). Karena itu angka di
bawah adalah CI untuk **rata-rata 10 seed**, bukan CI untuk satu sampel
test.

Wilson dipakai sebagai pemeriksaan untuk dua metrik yang memang proporsi,
accuracy dan coverage. Interval Wilson per seed tersimpan di
`per_seed[].accuracy_wilson_ci95` dan `per_seed[].coverage_wilson_ci95`,
sedangkan versi pooled ada di `confidence_intervals.metrics.*.pooled_wilson`.
Versi pooled hanya deskriptif karena mengabaikan tumpang tindih sampel
antar-seed; angka yang dikutip tetap bootstrap.

| Tugas | Metrik | Rata-rata | CI 95 % (bootstrap) | Rentang 10 seed |
|---|---:|---:|---:|---:|
| Sintetis | Accuracy | 0,7175 | 0,6850–0,7508 | 0,6250–0,8167 |
| Sintetis | NLL | 0,6709 | 0,6240–0,7173 | 0,5497–0,7896 |
| Sintetis | ECE sesudah kalibrasi | 0,1026 | 0,0927–0,1130 | 0,0745–0,1348 |
| Sintetis | Coverage conformal | 0,8967 | 0,8758–0,9158 | 0,8333–0,9333 |
| WDBC | Accuracy | 0,9667 | 0,9509–0,9807 | 0,9123–1,0000 |
| WDBC | NLL | 0,1459 | 0,0881–0,2061 | 0,0075–0,3481 |
| WDBC | ECE sesudah kalibrasi | 0,0386 | 0,0285–0,0478 | 0,0053–0,0660 |
| WDBC | Coverage conformal | 0,9158 | 0,8825–0,9421 | 0,7895–0,9825 |

ECE sebelum kalibrasi juga dihitung: sintetis 0,0986 (CI 0,0877–0,1089),
WDBC 0,0365 (CI 0,0270–0,0469).

Yang bisa dan tidak bisa disimpulkan dari interval ini:

1. **Akurasi sintetis: selisih logistic–MLP masih sekelas noise.** Rata-rata
   0,7175 vs 0,6833 adalah 3,4 poin, sedangkan setengah lebar CI akurasi
   3,3 poin. CI marginal tidak memberi bukti bahwa arsitektur terpilih lebih
   akurat pada tugas ini; yang terpisah adalah NLL. (Perbandingan
   berpasangan di bagian berikutnya mengubah kesimpulan ini untuk sintetis:
   selisih pada split yang sama punya CI yang tidak memuat nol.)
2. **NLL WDBC tidak bisa dibandingkan lintas studi.** CI 0,088–0,206
   sangat lebar karena NLL per seed membentang 0,008–0,348. Klaim yang sah
   hanya perbandingan berpasangan pada split yang sama (logistic vs MLP),
   bukan "NLL WDBC sekitar 0,15".
3. **ECE: arah kalibrasi tidak terbukti.** CI ECE sesudah kalibrasi
   (0,093–0,113 sintetis; 0,029–0,048 WDBC) dan sebelum kalibrasi saling
   tumpang tindih, jadi 10 seed belum memisahkan efek temperature scaling
   dari variasi split.
4. **Coverage konsisten dengan nominal 0,90.** CI-nya memuat 0,90 di kedua
   tugas (sintetis 0,876–0,916; WDBC 0,882–0,942), tetapi tetap ada 4/10
   dan 2/10 seed di bawah nominal — variasi per split nyata, pergeseran
   sistematis rata-rata tidak terbukti.
5. **Batas metode.** Percentile bootstrap dengan n = 10 tidak bisa melihat
   di luar 10 split yang dijalankan: CI-nya kondisional pada split ini dan
   tidak menangkap varians rasio split. Jangan menafsirkan CI sebagai
   jaminan populasi.

## Selisih berpasangan logistic − MLP

Angka di atas membandingkan dua rata-rata terpisah, dan tiap CI-nya masih
memuat variasi split. Dalam satu seed, kedua arsitektur dievaluasi pada
baris test yang **sama**, jadi selisih per seed membuang variasi itu.
Blok `paired_logistic_vs_mlp` di `summary.json` menyimpan selisih tersebut
(`accuracy` logistic − MLP, `nll` logistic − MLP) beserta intervalnya:
percentile bootstrap atas 10 seed (10.000 resampel, PRNG seed tetap), dan
setiap resampel mengambil pasangan kedua model dari split yang sama
sehingga varians split saling menghapus.

| Seed | Sintetis Δaccuracy | Sintetis ΔNLL | WDBC Δaccuracy | WDBC ΔNLL |
|---:|---:|---:|---:|---:|
| 1337 | +0,0500 | −0,1305 | +0,0175 | −0,0446 |
| 1338 | 0,0000 | −0,0062 | 0,0000 | +0,0069 |
| 1339 | +0,0167 | +0,0080 | −0,0175 | −0,1508 |
| 1340 | −0,0083 | −0,0919 | 0,0000 | −0,0833 |
| 1341 | +0,0667 | −0,0663 | 0,0000 | −0,1309 |
| 1342 | +0,0500 | −0,1164 | 0,0000 | +0,0186 |
| 1343 | −0,0083 | −0,1080 | −0,0175 | −0,0957 |
| 1344 | +0,0750 | −0,2414 | 0,0000 | −0,0148 |
| 1345 | +0,0583 | −0,0814 | +0,0175 | −0,0091 |
| 1346 | +0,0417 | −0,1730 | 0,0000 | −0,1536 |
| **Rata-rata** | **+0,0342** | **−0,1007** | **0,0000** | **−0,0657** |
| **CI 95 % berpasangan** | +0,0150–+0,0517 | −0,1459–−0,0589 | −0,0070–+0,0070 | −0,1041–−0,0282 |
| Seed logistic lebih baik | 7/10 (1 seri) | 9/10 | 2/10 (6 seri) | 8/10 |
| SD selisih | 0,0299 | 0,0697 | 0,0111 | 0,0625 |

Yang bisa dan tidak bisa disimpulkan:

1. **NLL: logistic lebih rendah di kedua tugas, dan buktinya bukan lagi
   "rata-rata terpisah".** Selisih berpasangan −0,1007 (CI −0,1459 sampai
   −0,0589) di sintetis dan −0,0657 (−0,1041 sampai −0,0282) di WDBC, dua
   CI tidak memuat nol, dan logistic menang di 9/10 serta 8/10 seed. Karena
   varians split sudah dihapus, ini klaim yang lebih kuat daripada "0,119
   vs 0,185" pada rata-rata terpisah — tetapi tetap kondisional pada 10
   split yang dijalankan, dan tetap bukan klaim bahwa NLL absolut WDBC
   sekitar 0,15.
2. **Accuracy: beda nyata di sintetis, tidak ada beda di WDBC.** Selisih
   sintetis +0,0342 (CI +0,0150 sampai +0,0517) tidak memuat nol, jadi pada
   tugas sintetis logistic memang lebih akurat daripada MLP, bukan hanya
   lebih rendah NLL. Di WDBC selisihnya 0,0000 (CI −0,0070 sampai +0,0070):
   6 dari 10 seed seri, 2 menang logistic, 2 menang MLP. Klaim "arsitektur
   terpilih lebih baik" karena itu hanya sah untuk NLL di WDBC.
3. **Interval berpasangan jauh lebih sempit, dan itu wajar.** Setengah
   lebar CI berpasangan sintetis 1,8 poin untuk accuracy dan 4,4 poin untuk
   NLL, dibanding 3,3 dan 4,7 poin pada CI marginal. Penyempitan ini bukan
   bukti tambahan dari data baru: ia berasal dari desain berpasangan, yang
   memang membuang variasi split yang sama-sama dialami kedua model.
4. **Batas metode.** n = 10 seed, dan resampel bootstrap hanya memilih ulang
   split yang ada. Selisih accuracy bersifat kuantan (1/120 = 0,83 poin di
   sintetis, 1/57 = 1,75 poin di WDBC), sehingga distribusi bootstrap-nya
   bergerigi dan ujung CI bisa jatuh tepat pada nilai kuantan. Baris test
   WDBC juga dipakai ulang antar-seed, jadi baris yang sama muncul di
   beberapa split; varians rasio split tetap tidak terukur di sini (lihat
   `runs/014-repeated-kfold/` untuk ukuran varians prosedur).

## Apa yang berubah dari kesimpulan run 001/002

1. **Seed 1337 bukan titik tengah.** Pada sintetis, akurasi seed 1337
   (0,6750) ada di bawah rata-rata 10 seed (0,7175) dan hanya 5,0 poin di
   atas minimum (0,6250). Rentang 0,6250–0,8167 berarti satu split bisa
   memberi kesan tugas ini 9 poin lebih sulit atau 10 poin lebih mudah
   daripada rata-rata. Klaim "akurasi 0,675" pada run 001 harus dibaca
   sebagai satu sampel, bukan performa tugas.
2. **Pemilihan model tidak stabil di WDBC.** Run 002 menyimpulkan logistic
   mengalahkan MLP di kedua dataset. Dengan 10 seed, validasi memilih
   **MLP pada 4 dari 10 seed** WDBC, dan rata-rata akurasi kedua
   arsitektur sama (0,9649). Yang tetap konsisten hanya NLL: logistic
   lebih rendah rata-ratanya (0,1189 vs 0,1846) dan pada sintetis
   logistic menang NLL di 9 dari 10 seed. Jadi klaim yang boleh dipertahankan
   adalah "logistic lebih baik pada NLL, bukan pada akurasi", dan itu pun
   tidak berarti selalu terpilih pada validation WDBC.
3. **Temperature scaling tidak memperbaiki ECE, dan itu bukan kebetulan
   satu split.** Rata-rata ECE justru naik di kedua tugas (sintetis
   0,0986 → 0,1026; WDBC 0,0365 → 0,0386), dengan delta per seed campuran
   (sintetis memburuk di 8/10 seed). Yang membaik secara konsisten adalah
   NLL: sintetis 0,6709 → 0,6650 (8/10 seed turun) dan WDBC 0,1459 →
   0,1074 (7/10 seed turun). Kesimpulan run 002 bahwa kalibrasi
   "memperbaiki ECE di WDBC" ternyata efek split: seed 1337 adalah satu
   dari tiga seed yang ECE-nya turun.
4. **Temperature tidak punya arah yang stabil di WDBC.** Nilainya
   0,399–3,341 (rentang 2,94). Arah "mempertajam" pada run 002 bukan sifat
   dataset, melainkan sifat split itu.
5. **Coverage conformal lebih rapuh daripada yang terlihat.** Rata-rata
   sintetis 0,8967 dan WDBC 0,9158 memang dekat nominal 0,90, tetapi
   rentangnya 0,833–0,933 dan 0,790–0,982, dengan 0–11 set kosong di
   WDBC. Dengan 57 sampel test, satu sampel = 1,75 poin coverage, jadi
   klaim "coverage 0,895" pada run 002 tidak bisa dibedakan dari noise.
6. **Kebijakan abstain tetap berperilaku seperti yang dilaporkan.** Set
   kosong selalu menjadi abstain; pada sintetis tidak ada set kosong di
   semua seed, jadi abstain murni dari ambang `max_prob` (0,217–0,367).
   Selective risk pada sampel yang dijawab tetap jauh di bawah risk pada
   semua sampel, konsisten dengan run 001/002.

## Lulus gate?

- [x] Gate 1: split, seed, dataset hash, config hash, dan metrik tercatat
      per seed; test tidak dipakai untuk memilih model, temperature, atau
      threshold pada seed mana pun.
- [x] Gate 2: reliability bins tersimpan per seed di tiap `metrics.json`;
      policy abstain set-kosong-diutamakan diukur di 20 run; OOD diukur
      pada kohort eksternal nyata di 10 split; varians, SD, dan stderr
      antar-seed dilaporkan per metrik di `summary.json`, bukan hanya
      disebut sebagai kekurangan.
- [x] Gate 2 (tambahan): interval kepercayaan 95 % untuk rata-rata
      accuracy, NLL, ECE, dan coverage dihitung dengan percentile bootstrap
      atas 10 seed, ditambah Wilson per seed untuk accuracy dan coverage;
      hasilnya ada di `summary.json` dan bagian "Interval kepercayaan 95 %".
- [ ] Belum: varians dari prosedur split berulang (repeated k-fold).
      Bootstrap di sini meresampel 10 split yang ada, bukan mengulang
      prosedur split, jadi varians rasio split tetap tidak terukur.

## Yang belum diukur

- Varians dari prosedur split berulang; CI bootstrap hanya meresampel 10
  split yang ada, jadi tidak menangkap varians rasio split dan akan
  menyempit atau melebar bila jumlah seed berubah.
- Varians akibat rasio split (0,5/0,15/0,15/0,1/0,1 tetap) — hanya seed
  yang divariasikan.
- Detektor OOD yang mampu menangkap pergeseran nyata: pada kohort
  eksternal, FNR masih 0,971 dan 0,857. Set eksternal juga hanya 42 kasus
  dengan modalitas dan skema fitur yang sama.
- Latency dan peak RAM.
- Dataset lain di luar sintetis dan WDBC.

## Batas penggunaan

- Bisa: menunjukkan bahwa angka run 001/002 adalah satu sampel, memberi
  rata-rata dan rentang 10 split, dan menandai klaim mana yang tidak
  bertahan (pemilihan model WDBC, arah temperature, perbaikan ECE).
- Belum bisa: menyimpulkan performa pada domain nyata; CI bootstrap berlaku
  untuk 10 split ini dan bukan jaminan populasi.
- Jangan dipakai untuk: keputusan medis, keputusan high-stakes, atau uang
  nyata.

## Cara replay

```bash
SEEDS="1337 1338 1339 1340 1341 1342 1343 1344 1345 1346" \
OUT=runs/004-seed-sweep ./scripts/seed-sweep.sh
```

Skrip membangun kedua contoh, menjalankan tiap seed, lalu memanggil
`train/seed_sweep.py` untuk menulis `summary.json`. Perintah tanpa argumen
(`cargo run -p jeumpa-decide --example probability_baseline`) tetap menulis
ke `runs/001-probability-baseline/` dengan seed 1337 seperti semula.
