# Laporan Fase 1 — varians repeated k-fold (sintetis dan WDBC)

- Tanggal: 2026-12-08
- Git SHA: worktree (perubahan belum di-commit saat run)
- Perangkat: CPU x86-64, Linux, `rustc 1.100.1`, tanpa dependensi eksternal
- Perintah: `./target/debug/examples/repeated_kfold synthetic runs/014-repeated-kfold 5 5`
  dan `... wdbc ...`, lalu `python3 train/repeated_kfold.py runs/014-repeated-kfold`
- Bukti: `runs/014-repeated-kfold/summary.json`, 25 `metrics.json` per tugas
  (`<tugas>/repeat-<r>/fold-<f>/metrics.json`)
- Durasi: 29 s sintetis, 32 s WDBC

## Mengapa run ini ada

Interval 95 % di `runs/004-seed-sweep` adalah percentile bootstrap atas 10
seed. Seed mengganti split, jadi interval itu hanya menggambarkan 10 split
yang dijalankan; varians akibat pembagian data (rasio/partisi) belum
terukur dan sudah dicatat sebagai keterbatasan di `TODO.md`,
`crates/jeumpa-decide/USABLE.md`, dan README.

Run ini mengukur varians itu langsung: dataset **tetap**, partisi diulang
5 kali (R = 5), tiap pengulangan memakai 5 lipatan (K = 5), sehingga ada
25 evaluasi uji per tugas. Untuk setiap lipatan, satu lipatan menjadi
final test dan sisa 90 % dibagi lagi dengan protokol lima peran yang sama
seperti Gate 1: train / validation / probability-calibration /
conformal-calibration = 0,5 / 0,15 / 0,15 / 0,1 dari total, dinormalkan
atas bagian non-test (0,9). Jadi rasio antar-peran tetap sama; hanya
ukuran absolutnya menyusut karena test dipisahkan lebih dulu.

Tidak ada model, metrik, kalibrasi, conformal, atau kebijakan yang
berubah. Standardisasi fitur memakai statistik train lipatan; pemilihan
model pada validation berdasarkan NLL; temperature dan conformal difit
pada lipatannya sendiri; evaluasi sekali pada final test lipatan.
Seed untuk partisi, fitting, dan MLP diturunkan deterministik dari
`1337 + 10_000·repeat + fold`, jadi run ini bisa direplay.

Perbedaan yang harus dibaca bersama angka:

- Data sintetis **tidak** dibangkitkan ulang per pengulangan; yang diukur
  hanya varians partisi, bukan varians pembangkitan dataset. Seed sweep
  mengukur keduanya sekaligus.
- Lipatan uji lebih besar (240 sampel sintetis vs 120; 114 WDBC vs 57)
  dan train lebih kecil (533 vs 600; 253 vs 284), karena test dipisahkan
  lebih dulu. Mean tidak diharapkan identik dengan seed sweep; yang
  dibandingkan adalah lebar intervalnya.

## Angka

Model terpilih: sintetis logistic 25/25 lipatan; WDBC logistic 17/25,
MLP 8/25. Coverage nominal 0,90; 6/25 lipatan sintetis dan 3/25 lipatan
WDBC berada di bawah nominal.

`s2` adalah varians sampel dari 25 skor lipatan. Interval "corrected"
memakai varians Nadeau–Bengio `(1/(R·K) + n_test/n_train)·s2` dengan
Student t, df = 24; `fold_sd` dan `repeat_sd` dilaporkan sebagai
deskripsi, bukan sebagai dasar interval.

### Sintetis (3 kelas, dataset seed 1337)

| Metrik | Mean | Min–maks | fold_sd | repeat_sd | Corrected 95 % | 10-seed 95 % | Rasio lebar |
|---|---:|---:|---:|---:|---|---|---:|
| Accuracy | 0,7032 | 0,6542–0,7458 | 0,0227 | 0,0050 | 0,6697–0,7366 | 0,6850–0,7508 | 1,02 |
| NLL (sebelum kalibrasi) | 0,6770 | 0,5845–0,7813 | 0,0430 | 0,0044 | 0,6136–0,7404 | 0,6240–0,7173 | 1,36 |
| ECE (sesudah kalibrasi) | 0,0652 | 0,0322–0,1029 | 0,0147 | 0,0029 | 0,0435–0,0868 | 0,0927–0,1130 | 2,13 |
| Coverage conformal | 0,9175 | 0,8417–0,9792 | 0,0340 | 0,0202 | 0,8674–0,9676 | 0,8758–0,9158 | 2,50 |

### WDBC (2 kelas, 569 sampel)

| Metrik | Mean | Min–maks | fold_sd | repeat_sd | Corrected 95 % | 10-seed 95 % | Rasio lebar |
|---|---:|---:|---:|---:|---|---|---:|
| Accuracy | 0,9754 | 0,9474–1,0000 | 0,0138 | 0,0025 | 0,9550–0,9958 | 0,9509–0,9807 | 1,37 |
| NLL (sebelum kalibrasi) | 0,1045 | 0,0161–0,2828 | 0,0651 | 0,0085 | 0,0085–0,2004 | 0,0881–0,2061 | 1,63 |
| ECE (sesudah kalibrasi) | 0,0303 | 0,0053–0,0645 | 0,0140 | 0,0036 | 0,0097–0,0510 | 0,0285–0,0478 | 2,15 |
| Coverage conformal | 0,9276 | 0,8772–0,9825 | 0,0285 | 0,0064 | 0,8856–0,9697 | 0,8825–0,9421 | 1,41 |

## Lulus gate?

Tidak ada gate baru yang dinilai. Gate 4 tetap `[ ]`; hasil tahap B tidak
berubah.

## Yang mengejutkan

Bootstrap 10 seed **meremehkan** ketidakpastian ECE dan coverage sekitar
dua kali lipat pada kedua tugas (rasio lebar 2,13/2,50 sintetis dan
2,15/1,41 WDBC). Untuk accuracy, lebar hampir sama (1,02/1,37); untuk NLL
bootstrap lebih sempit 1,36–1,63 kali. Jadi klaim "ECE 0,103
(0,093–0,113)" dan "coverage 0,897 (0,876–0,916)" terlalu sempit bila
yang dimaksud varians prosedur split, bukan varians 10 split itu saja.
Urutan kesimpulan tidak berubah (ECE tetap di bawah target 0,15; coverage
tetap konsisten dengan nominal 0,90 hanya sampai noise), tetapi derajat
kepercayaannya lebih rendah daripada yang tersirat di README.

Mean ECE sintetis di sini 0,065 jauh di bawah 0,103 dari seed sweep.
Penyebabnya belum diverifikasi; kandidat yang paling masuk akal adalah
train lebih kecil (533 vs 600), test lebih besar (240 vs 120) karena ECE
15 bin sensitif pada jumlah sampel per bin, dan dataset yang tetap.
Angka ini tidak dipakai untuk mengoreksi README; yang dipakai adalah
perbandingan lebar interval.

## Yang belum diukur

- Varians pembangkitan dataset sintetis di dalam repeated k-fold: dataset
  dibekukan pada seed 1337, jadi hanya partisi yang berulang.
- Stratifikasi lipatan per kelas: lipatan diacak tanpa stratifikasi, jadi
  keseimbangan kelas per lipatan hanya karena peluang.
- Koreksi Nadeau–Bengio adalah aproksimasi; ia tidak menghapus korelasi
  antar-lipatan sepenuhnya, hanya memasukkan rasio n_test/n_train.
- Pengaruh jumlah lipatan (K) dan pengulangan (R): hanya K = R = 5 diukur.
- Tidak ada pengukuran latency/RAM di run ini.

## Batas penggunaan

- Bisa: membandingkan lebar interval bootstrap 10 seed dengan varians
  prosedur split berulang pada tugas dan pipeline yang sama.
- Belum bisa: mengklaim interval konfiden universal untuk model ini di
  luar protokol 5×5 dan dataset yang diukur; mengklaim sebab perbedaan
  mean terhadap seed sweep.
- Jangan dipakai untuk: mengutip ECE atau coverage dengan interval yang
  lebih sempit daripada tabel di atas, atau membandingkan WDBC dan
  sintetis sebagai tingkat kesulitan.

## Langkah berikutnya

Bila ingin mean yang sebanding dengan seed sweep, ulangi desain ini dengan
dataset sintetis yang dibangkitkan ulang per pengulangan, atau dengan
K = 10 dan R = 10 untuk melihat apakah lebar interval menyusut menuju
bootstrap.
