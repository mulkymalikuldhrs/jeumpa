# Tahap B — rancangan predictor coarse-to-fine dan early exit

Status: **revisi 2026-12-05 — sudah diimplementasikan dan diukur; hasilnya
negatif, jadi pekerjaan berhenti dan Gate 4 tetap `[ ]`.** Rancangan di
bawah ini tidak diubah setelah angka keluar; yang ditambahkan hanya
catatan implementasi dan hasil.
Rujukan: ADR-0006 (tahap B, Gate 4) dan ADR-0005 (batas ≤40M, bukti di
`runs/`).

Dokumen ini menetapkan **apa yang akan diuji** sebelum kode ditulis,
supaya hasilnya tidak ditafsirkan setelah angka keluar. Ambang di sini
ditetapkan lebih dulu; kalau implementasi mengubahnya, perubahan harus
tercatat sebagai revisi dokumen ini, bukan penyesuaian diam-diam.

## 1. Bentuk predictor

Token tahap A memetakan satu vektor fitur menjadi satu kode per level:
`c = (c1, …, cL)`, dengan `L = 3` level dan `K = 16` entri per level.
Jalur keputusan berjalan bertahap pada token itu, bukan pada fitur mentah.

**Coarse path (level 1).** Hanya `c1` yang dipakai. Embedding codebook
level 1 (`K × d`, sudah dilatih di tahap A) memberi vektor `e1`, lalu
satu lapisan linear menghasilkan logits kelas dan distribusi
`p_coarse(y | e1)`.

**Fine path (level 2–3).** Dipakai bila coarse path tidak yakin. Masukannya
`[e1, e2, e3, r]` dengan `e2`, `e3` embedding level 2 dan 3, dan `r`
residu ternormalisasi yang tersisa setelah tiga level (dimensi `d`).
Satu hidden layer 16 unit (`tanh`) lalu linear ke kelas menghasilkan
`p_fine(y | e1, e2, e3, r)`.

Kedua path punya temperature sendiri yang difit pada
probability-calibration split, dan conformal split terpisah per path.
Tidak ada bobot yang diubah saat inference.

## 2. Aturan early exit

Keputusan keluar diambil pada coarse path bila **kedua** syarat terpenuhi:

- `max p_coarse ≥ τ`, dengan `τ` dipilih pada split validation;
- margin `p(1) − p(2) ≥ m`, dengan `m` juga dari split validation.

`τ` dan `m` dipilih sebagai pasangan yang memberi selective risk coarse
path tidak lebih buruk dari baseline pada validation, dengan exit rate
tertinggi. Nilai akhirnya dibekukan, dicatat di `metrics.json`, dan ikut
config hash. Selain kondisi itu, fine path dijalankan.

Konsekuensi yang harus dilaporkan, bukan disembunyikan: distribusi
keluaran berbeda antara dua path, jadi kalibrasi, coverage, dan set size
dilaporkan **per path dan gabungan**. Laporan gabungan yang lebih bagus
dari salah satu path adalah tanda ada bias seleksi, bukan prestasi.

## 3. Data dan split

- Kendaraan utama: `synthetic-gaussian-blobs-v1`, split lima arah yang
  sama dengan Gate 1 (seed 1337, lalu sweep 10 seed 1337–1346).
- Kendaraan kedua: WDBC (UCI ID 17, CC BY 4.0), split dan seed yang sama
  dengan `runs/002-wdbc-baseline`.
- Codebook dilatih **hanya pada train split** dan dibekukan sebelum
  kalibrasi; tidak ada final-test tuning. WDBC test hanya 57 sampel, jadi
  selisih kecil tidak boleh disebut perbaikan.

## 4. Metrik yang dibandingkan

Dibandingkan terhadap baseline Gate 1 yang sudah tercatat, bukan terhadap
angka baru yang dihitung ulang dengan aturan berbeda.

| Metrik | Baseline Gate 1 | Sumber |
|---|---|---|
| Accuracy | sintetis 0,675; WDBC 0,982 | `runs/001-probability-baseline/`, `runs/002-wdbc-baseline/` |
| Brier | sintetis 0,4362; WDBC 0,0243 | `runs/001-probability-baseline/`, `runs/002-wdbc-baseline/` |
| NLL | sintetis 0,7272; WDBC 0,0484 | `runs/001-probability-baseline/`, `runs/002-wdbc-baseline/` |
| ECE (15 bin) | sintetis 0,1009; WDBC 0,0184 | `runs/001-probability-baseline/`, `runs/002-wdbc-baseline/` |

Yang wajib dilaporkan untuk NCM, per seed dan agregat:

1. accuracy, Brier, NLL, dan ECE — keseluruhan, coarse path saja, fine
   path saja;
2. coverage empiris pada nominal 0,90, average set size, jumlah set
   kosong — per path dan gabungan;
3. abstention rate, selective risk, dan alasan abstain dengan policy
   ambang 0,60 yang sama seperti Gate 2;
4. exit rate, serta latensi p50/p95 untuk batch dan satu baris pada
   build `--release`, diukur dengan harness yang sama seperti Gate 3;
5. jumlah parameter gabungan: codebook ketiga level, kedua head, dan
   temperature; conformal bukan parameter terlatih.

Rata-rata 10 seed dilaporkan bersama stderr; satu seed tidak cukup untuk
mengklaim perbaikan.

## 5. Batas parameter gabungan

Plafon keras tetap **40.000.000** parameter untuk satu konfigurasi
inference (ADR-0005, Gate 4). Rancangan ini jauh di bawahnya:

| Komponen | Perhitungan | Parameter |
|---|---|---:|
| Codebook residual-VQ (3×16×d) | WDBC `d=30`, sintetis `d=4` | 1.440 / 192 |
| Coarse head | 16×C + C | 34 / 34 |
| Fine head | (4d)×16 + 16 + 16×C + C | 1.970 / 306 |
| Temperature per path | 2 skalar | 2 |

Fine head menerima `[e1, e2, e3, r]`, yaitu empat vektor berdimensi `d`.
Perkiraan total: **≈ 3.450 parameter pada WDBC dan ≈ 530 pada tugas
sintetis**, jauh di bawah plafon. Angka pasti dihitung dari kode dan
dicatat di `metrics.json`, bukan diklaim dari tabel ini.

Aturan keras: bila implementasi melewati 100.000 parameter gabungan,
pekerjaan berhenti dan alasannya dicatat — pada tugas sekecil ini,
pembesaran model bukan trade-off yang dibenarkan.

## 6. Kapan Gate 4 lulus, kapan berhenti

Gate 4 hanya lulus bila **semua** syarat berikut terukur:

1. Brier dan NLL agregat 10 seed tidak lebih buruk dari baseline di luar
   noise (selisih rata-rata ≤ 1 stderr, atau lebih baik).
2. ECE < 0,15 dan coverage empiris dalam ±0,03 dari nominal 0,90, baik
   gabungan maupun per path.
3. Selective risk pada sampel yang dijawab tidak lebih buruk dari
   baseline Gate 2 pada policy yang sama.
4. Parameter gabungan ≤ 40M, dan ≤ 100k sesuai aturan di atas.
5. Ada manfaat yang jelas: salah satu dari
   - Brier atau NLL lebih baik dengan selisih rata-rata > 1 stderr;
   - latensi p95 lebih rendah ≥ 20% pada metrik probabilitas setara;
   - exit rate tinggi dengan metrik setara dan biaya fine path terukur.

Bila tidak ada satu pun manfaat pada poin 5, hasilnya **berhenti**: NCM
tidak dipromosikan, dan laporan mencatat hasil negatif beserta angkanya.
Hasil negatif yang terukur tetap sah dan tetap disimpan.

## 7. Bukti yang harus ada sebelum gate diklaim

- `runs/004-ncm-baseline/REPORT.md` dan `summary.json`, plus
  `<tugas>/seed-<seed>/metrics.json` untuk 20 run, termasuk hash codebook,
  config hash, `τ`/`m`, dan exit rate per seed. Run pertama 2026-12-05 ada
  di `runs/009-ncm-baseline/` dengan susunan berkas yang sama.
- Replay dua proses untuk satu konfigurasi, mengikuti pola Gate 3.
- Replay lintas lingkungan (`runs/010-replay-cross/`): versi rustc lain
  pada target yang sama harus identik; target lain (`wasm32-wasip1`) dan
  ISA lain (`aarch64-unknown-linux-gnu` lewat qemu-user) harus identik
  untuk tokenizer, dan pergeseran probabilitas predictor dilaporkan
  sebagai toleransi terukur, bukan diklaim bit-exact. Pengukuran 10 seed
  ada di `runs/011-replay-drift/`: keputusan identik di semua seed,
  selisih besaran <4e-4. Usulan libm deterministik:
  `docs/adr/0008-libm-deterministik.md`.
- Perbandingan berdampingan dengan baseline Gate 1 pada tabel yang sama.
- `USABLE.md` `jeumpa-ncm` diperbarui: apa yang terbukti dan apa yang
  tidak.

Tanpa berkas itu, Gate 4 tetap `[ ]` di `docs/criteria.md`.

## 8. Hasil implementasi (revisi 2026-12-05)

Bukti: `runs/004-ncm-baseline/` (20 run, 10 seed × 2 tugas) dan
`runs/008-ncm-tokenizer/` untuk tahap A. Run pertama 2026-12-05 disimpan di
`runs/009-ncm-baseline/` karena nomor 004 saat itu dipakai sweep Gate 1/2;
isi rancangan tidak berubah. Pada 2026-12-06 harness beku yang sama
dijalankan ulang ke `runs/004-ncm-baseline/` sesuai §7; angka per seed
identik dengan run 009, hanya latensi dan metadata sesi yang berbeda, dan
`runs/009-ncm-baseline/` dibiarkan utuh sebagai catatan run pertama.

Implementasi ada di `crates/jeumpa-ncm/src/predictor.rs`:
`train_codebooks` (k-means residual deterministik), `LinearHead`,
`MlpHead`, `NcmPredictor` dengan `select_exit` pada grid τ ∈ {0,50 … 0,95}
dan m ∈ {0,00 … 0,40}. Parameter gabungan terhitung 530 (sintetis) dan
3.472 (WDBC), di bawah batas 100k.

| Metrik gabungan, 10 seed | Sintetis | WDBC | Pembanding Gate 1/2 |
|---|---:|---:|---:|
| NLL | 0,7507 | 0,2277 | 0,6709 / 0,1189 |
| Brier | 0,4347 | 0,0866 | 0,3951 / 0,0565 |
| ECE | 0,0954 | 0,0542 | 0,1026 / 0,0386 |
| Coverage | 0,9117 | 0,9263 | 0,8967 / 0,9158 |
| Selective risk | 0,2433 | 0,0382 | 0,2069 / 0,0202 |
| Exit rate | 0,689 | 0,474 | — |

Syarat §6: poin 1 gagal (Brier dan NLL lebih buruk > 1 stderr di kedua
tugas), poin 2 dan 4 lulus, poin 3 gagal (selective risk lebih buruk),
poin 5 tidak terpenuhi (latensi fine path hanya 1–4,5 µs/baris sehingga
penghematan early exit tidak dibarengi metrik setara). **Keputusan:
berhenti**; tidak ada lanjutan model yang lebih besar dari data ini.

Pada 2026-12-07 §4 butir 4 diukur ulang dengan bentuk harness Gate 3
(p50/p95 batch dan satu baris) dan baseline Gate 1 diukur di harness yang
sama: `runs/013-ncm-latency/`. NCM routed 0,94/8,92 µs per baris versus
0,047/0,078 µs untuk logistic (20× dan 114× lebih lambat), jadi early
exit tidak pernah membuat NCM lebih murah daripada baseline. Ini
menguatkan poin 5 yang tidak terpenuhi, bukan mengubah keputusan.

Batas tafsir yang dicatat: codebook dilatih hanya pada train split, dan
kualitasnya dipisahkan pada run terpisah. `train/codebook.py` melatih
codebook yang sama di luar Rust (terbukti bit-identik dengan
`train_codebooks` lewat `crates/jeumpa-ncm/examples/codebook_parity.rs`) dan
mengukur rekonstruksinya pada data nyata: final test WDBC MSE 6,21 ± 1,15
(R² 0,777) versus 27,31 untuk kontrol acak, 77,4 % lebih rendah, dengan
jarak overfit yang terlihat (train 3,66). Jadi kegagalan tahap B bukan
kegagalan codebook merekonstruksi fitur; kegagalan itu ada di langkah
berikutnya, memakai token untuk memisahkan kelas. Rincian:
`runs/012-codebook-reconstruction/REPORT.md`. Uji ini tetap mengukur
implementasi ini pada dua tugas ini, bukan "NCM secara umum".

Ukuran codebook disapu terpisah di `runs/016-codebook-size-sweep/`
(1/2/3 level × 8/16/32 entri, 10 seed, WDBC). Setiap langkah masih
menurunkan MSE final test di 10/10 seed, jadi tidak ada plateau di dalam
grid, tetapi imbalan per parameter turun sekitar 23 kali, jarak
train-test membesar dari 0,80 ke 3,32, dan 3 level × 8 entri mengalahkan
1 level × 32 entri dengan lebih sedikit parameter. 4 level atau 64 entri
tidak diukur, jadi tidak ada klaim di luar grid itu.

Pertanyaan yang tersisa dari kedua run itu — apakah kelas masih terbaca
setelah tokenisasi — diukur di `runs/017-tokenization-probe/` dengan
classifier yang sama pada fitur asli dan fitur hasil rekonstruksi: akurasi
final test 0,9509 versus 0,9649 pada codebook 3 level × 32 entri (selisih
1,4 poin persen, di bawah SD antar-seed 0,03), tetapi NLL 0,201 versus
0,119 dan Brier 0,083 versus 0,056. Jadi tokenizer mempertahankan
pemisahan kelas, tetapi merusak kualitas probabilitas. Itu menjelaskan
mengapa tahap B tetap negatif pada poin 5 walaupun tokenizer-nya tidak
menghapus label.

Codebook yang dilatih di `train/` juga ditulis dalam bentuk yang bisa
dimuat tokenizer Rust: `codebook.vq`, format kanonik
`jeumpa-residual-codebook` v1 (`docs/codebook-format.md`). Nilainya bit
`f32`, bukan angka desimal, dan berkas diakhiri checksum FNV-1a 64, sehingga
berkas yang berubah satu bit ditolak. Pada 10 seed, `ResidualVq::from_text`
memulihkan berkas yang ditulis ulang byte-identik dan kode train yang sama
(`serialization.json`); ini sifat pemuatan, bukan klaim bahwa tokenizer
cukup untuk klasifikasi.

## 9. Risiko yang sudah diketahui

- **Tokenisasi membuang informasi.** Predictor hanya melihat code
  residual-VQ; bila kodebook tidak menangkap struktur yang relevan,
  NCM kalah bukan karena arsitekturnya. Format simpan kanonik menjamin
  tokenizer yang sama setelah dimuat, bukan bahwa codebook-nya memadai.
- **Bias seleksi early exit.** Path yang keluar lebih dulu cenderung
  lebih mudah; metrik gabungan bisa tampak lebih baik tanpa model yang
  lebih baik.
- **Sampel kecil.** WDBC test 57 baris dan 42 kasus OOD; perbedaan di
  bawah beberapa poin persen tidak dapat disimpulkan.
- **Latensi tidak terukur pada skala ini.** Graph Gate 3 hanya puluhan
  mikrodetik, sehingga keunggulan early exit bisa tenggelam di noise.
  Bila itu terjadi, poin 5 tidak terpenuhi dan hasilnya berhenti — bukan
  diklaim sebagai kemenangan.
