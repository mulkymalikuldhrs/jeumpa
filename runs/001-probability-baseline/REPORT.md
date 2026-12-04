# Laporan Fase 1 — probability baseline (tugas sintetis)

- Tanggal: 2026-12-03
- Git SHA: worktree (belum di-commit saat run)
- Perangkat: CPU x86-64, Linux, `rustc 1.100.1`
- Durasi: beberapa detik
- Dataset/split manifest: `synthetic-gaussian-blobs-v1`, seed 1337,
  SHA256 `f106d4b9e024dd28e552d545452f9fe8a8cca6f37458b74ee4d7370a412bf761`
- Model/config hash: `sha256:9d25485e63d48dfcea32483c7233c1b70f932176d97c2fa211e380cfa990ec4c`

> **Status klaim (2026-12-03):** seluruh angka di laporan ini berasal dari
> satu seed (1337) dan satu split. Sweep 10 seed ada di
> `runs/004-seed-sweep/`: akurasi model terpilih rata-rata 0,7175
> (rentang 0,6250–0,8167), NLL 0,6709 (0,5497–0,7896), ECE sesudah
> kalibrasi 0,1026 (0,0745–0,1348), coverage 0,8967 (0,8333–0,9333).
> Angka di bawah adalah satu sampel dari rentang itu, bukan estimasi.

## Yang dikerjakan

Tugas klasifikasi 3 kelas dengan 4 fitur, 400 sampel per kelas, noise
Gaussian varians 1, pusat kelas didokumentasikan di contoh. Data dibagi
lima arah dengan seed yang sama: 600 train, 180 validation, 180
probability-calibration, 120 conformal-calibration, 120 test. Tiga
baseline dilatih dan dievaluasi; model dipilih pada validation, kalibrasi
di-fit pada split kalibrasi, conformal di-fit pada split conformal, dan
test hanya dipakai sekali.

## Angka

| Metrik | Prior | Logistic | MLP | Split | Catatan |
|---|---:|---:|---:|---|---|
| Accuracy | 0,275 | 0,675 | 0,625 | test | 120 sampel |
| Brier | 0,6697 | 0,4362 | 0,5039 | test | jumlah kuadrat per sampel |
| NLL | 1,1032 | 0,7272 | 0,8577 | test | clip 1e-12 |
| NLL validasi | — | 0,6100 | 0,7272 | validation | kriteria pemilihan model |
| ECE sebelum kalibrasi | — | 0,0979 | — | test | 15 bin equal-width |
| ECE sesudah kalibrasi | — | 0,1009 | — | test | T = 1,183 |
| NLL sesudah kalibrasi | — | 0,7173 | — | test | turun dari 0,7272 |
| Brier sesudah kalibrasi | — | 0,4315 | — | test | turun dari 0,4362 |
| Coverage conformal | — | 0,9083 | — | test | nominal 0,90; 0 set kosong, 41 set tunggal |
| Average set size | — | 1,80 | — | test | 120 sampel |
| Abstention rate | — | 0,3417 | — | test | ambang 0,60; 41 low-confidence, 0 set kosong |
| Selective risk | — | 0,2278 | — | test | 79 sampel dijawab |
| Latency / RAM | N/A | N/A | N/A | — | tidak diukur |

Parameter: prior 3, logistic 15, MLP 131. Semua jauh di bawah plafon 40M.

## Lulus gate?

- [x] Gate 1 untuk tugas sintetis ini.
- [x] Gate 2: reliability bins tersimpan di `metrics.json` (15 bin, count
  berjumlah 120); OOD/unbound diukur pada run 002. Policy abstain
  memperlakukan set kosong sebagai abstain; pada run ini tidak ada set
  kosong (0 dari 120), jadi hasilnya sama dengan policy `max_prob` saja.

## Yang mengejutkan

1. **MLP kalah dari logistic regression** pada data ini. Validasi memilih
   logistic (NLL 0,6100 vs 0,7272). Ini alasan aturan "MLP bukan asumsi
   lebih baik" ada.
2. **Temperature scaling tidak memperbaiki ECE.** NLL dan Brier turun,
   tetapi ECE naik tipis 0,0979 → 0,1009 pada 120 sampel test. Dengan
   sampel sekecil ini selisih itu bisa berupa noise; tetap dilaporkan
   sebagai hasil campuran, bukan keberhasilan.
3. Contoh pertama kalibrasi saya salah memasang temperature pada MLP
   padahal model terpilih adalah logistic. Sudah diperbaiki dan angka di
   atas berasal dari model terpilih.

## Yang belum diukur

- Interval kepercayaan formal: varians antar-seed sudah diukur pada 10
  seed di `runs/004-seed-sweep/`, tetapi rentang min–maks bukan CI.
- OOD/unbound.
- Reliability diagram sebagai gambar. Bin dan statistiknya sudah
  tersimpan di `metrics.json` bagian `reliability` (15 bin, sebelum dan
  sesudah kalibrasi).
- Latency dan peak RAM.
- Kinerja pada dataset nyata.

## Batas penggunaan

- Bisa: memverifikasi pipeline probabilitas, split, metrik, kalibrasi,
  conformal, dan abstain berjalan serta dapat direplay.
- Belum bisa: menyimpulkan kualitas pada domain nyata.
- Jangan dipakai untuk: keputusan high-stakes atau uang nyata.

## Langkah berikutnya

Reliability bins sudah tersimpan. OOD/unbound baseline dan pengukuran
pada dataset nyata ada di run 002 (`runs/002-wdbc-baseline/`), bersama
catatan bahwa set unbound-nya masih sintetis.
