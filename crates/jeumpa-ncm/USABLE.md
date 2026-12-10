# jeumpa-ncm — yang bisa dan tidak bisa

Tahap A dan B ADR-0006 sudah diukur. Tahap A: tokenizer residual-VQ
deterministik, dengan bukti di `runs/008-ncm-tokenizer/`. Tahap B:
predictor coarse-to-fine dengan early exit, diukur pada 10 seed sintetis
dan WDBC di `runs/004-ncm-baseline/` — bukti kanonik, hasil rerun
2026-12-06 di path yang diminta ADR-0006 §7. `runs/009-ncm-baseline/`
adalah run pertama 2026-12-05 yang disimpan sebagai arsip; angka per
seed identik, hanya nama sesi, latensi, dan metadata sesi berbeda.
Hasilnya **negatif**, jadi NCM tidak dipromosikan dan Gate 4 tetap `[ ]`.
Belum ada generator.

## Bisa

- **Encode** satu vektor f32 menjadi satu kode `u32` per level:
  `ResidualVq::encode`. Level pertama mengodekan input, level berikutnya
  mengodekan residunya.
- **Decode** kode kembali menjadi vektor dengan menjumlahkan vektor
  codebook terpilih: `ResidualVq::decode`.
- **Quantize** sekali jalan, mengembalikan kode dan rekonstruksinya:
  `ResidualVq::quantize`.
- **Menolak** input non-finite, panjang input yang salah, codebook yang
  bentuknya rusak, bobot codebook non-finite, jumlah kode yang salah, dan
  kode di luar jangkauan. Jarak kuadrat yang meluap menjadi tak hingga
  (`VqError::DistanceOverflow`) dan penjumlahan vektor yang meluap
  (`ReconstructionOverflow`) juga ditolak, bukan diganti indeks 0 atau
  tak hingga. Semua kegagalan adalah `VqError` yang menyebut
  level/entri/indeks, bukan default diam-diam.
- **Menyimpan dan memuat** tokenizer dalam format kanonik
  `jeumpa-residual-codebook` v1: `ResidualVq::to_text` dan `from_text`.
  Nilai disimpan sebagai bit `f32` (8 digit heksadesimal), bukan angka
  desimal, sehingga muat ulang tidak membulatkan ulang nilai dan tidak
  membalik pemenang pada jarak kembar. Checksum FNV-1a 64 menolak berkas
  yang berubah, terpotong, atau berasal dari versi lain; spesifikasinya di
  `docs/codebook-format.md`.

## Determinisme

Kode untuk input yang sama selalu sama, tanpa RNG, jam, atau iterasi hash.
Yang perlu disebut sebagai syarat: operasi `f32` mengikuti IEEE-754 (tanpa
presisi berlebih `x87`) dan jarak tidak meluap — luapan kini menjadi
error, bukan kode 0. Bukti lintas lingkungan yang sudah diukur:
`runs/010-replay-cross/` (host, rustc kedua, `wasm32-wasip1` di wasmtime,
`aarch64-unknown-linux-gnu` di qemu-user) melaporkan tokenizer identik;
target lain tidak diklaim.

- tidak ada RNG, jam, atau iterasi hash di jalur encode/decode;
- pencarian tetangga berjalan pada urutan indeks naik;
- jarak kembar dimenangkan indeks terkecil, diuji dengan codebook yang
  memuat tiga vektor identik;
- penjumlahan residu mengikuti urutan level yang tetap.

Tes mengunci hasilnya pada kode yang ditulis eksplisit (`[1, 0]`), lalu
mengulang encode di empat thread. Perubahan urutan pencarian akan
menggagalkan tes, bukan lolos sebagai "hasil baru".

Stabil antar-jalan dan antar-simpan diuji terpisah, karena panggilan
berulang di satu proses tidak membuktikannya:

- `crates/jeumpa-ncm/data/golden-tokenizer.txt` memuat codebook 3 level, 8 input, dan kode
  harapan yang dihitung tangan (termasuk beberapa jarak kembar).
- Bin `ncm_codes` mencetak kode untuk fixture itu.
- `tests/stability.rs` menjalankan bin tersebut **tiga kali sebagai proses
  anak**, membandingkan stdout antar-proses dan dengan fixture, lalu
  menguji bahwa hasil `decode` di-encode ulang menjadi kode yang sama.
- `crates/jeumpa-ncm/data/golden-codebook.vq` adalah codebook golden dalam
  bentuk kanonik. Tes memuatnya, membandingkan bit dengan angka desimal di
  fixture, dan `ncm_codes` membaca berkas itu (bukan array di kode) di
  ketiga proses anak; teks yang ditulis ulang harus byte-identik.

Perbedaan RNG, jam, alamat memori, atau urutan iterasi hash antar-jalan
akan muncul sebagai keluaran yang berbeda dan menggagalkan tes.

## Belum bisa

- **Kualitas codebook hasil latihan pada data nyata — sudah diukur, bukan
  lagi celah.** `runs/012-codebook-reconstruction/` melatih codebook yang
  sama lewat `train/codebook.py` (bit-identik dengan `train_codebooks`,
  dicek `codebook_parity`) dan mengukur rekonstruksi pada final test WDBC:
  MSE 6,21 ± 1,15 (R² 0,777) versus 27,31 untuk codebook acak, 77,4 % lebih
  rendah. Angka itu properti tokenizer, bukan model: kelas masih terbaca
  setelah rekonstruksi (`runs/017-tokenization-probe/`: akurasi 0,9509
  versus 0,9649 pada fitur asli), tetapi probabilitasnya memburuk (NLL
  0,201 versus 0,119, Brier 0,083 versus 0,056), dan hasil tahap B tetap
  negatif.
  `codebook.vq` untuk 10 seed dimuat ulang Rust dan memulihkan kode train
  yang sama (`serialization.json`). Ukuran codebook juga disapu 1/2/3
  level × 8/16/32 entri (`runs/016-codebook-size-sweep/`): setiap
  tambahan masih menurunkan MSE test di 10/10 seed, tetapi imbalan per
  parameter turun sekitar 23 kali, dan 3 level × 8 entri (720 parameter,
  MSE 7,65) lebih baik daripada 1 level × 32 entri (960 parameter, MSE
  10,66). Di luar grid itu tidak diukur.
- **Mengalahkan baseline Gate 1.** Sudah diukur dan **tidak**: NCM 10 seed
  memberi NLL 0,7507 (sintetis) dan 0,2277 (WDBC) versus 0,6709/0,1189
  untuk logistic pada split yang sama, dan Brier juga lebih buruk di luar
  satu stderr. Rincian dan keputusan berhenti: `runs/004-ncm-baseline/`.
- **Manfaat early exit.** Exit rate 0,689 (sintetis) dan 0,474 (WDBC),
  tetapi latensi fine path hanya 1–4,5 µs/baris, jadi penghematannya
  mikro dan tidak dibarengi metrik yang setara. Pada harness yang sama
  (`runs/013-ncm-latency/`), NCM routed 0,94/8,92 µs per baris versus
  0,047/0,078 µs untuk baseline logistic — 20× dan 114× lebih lambat,
  jadi early exit tidak menghasilkan keunggulan biaya terhadap Gate 1.
- **Integrasi ONNX atau `jeumpa-decide`.** Belum ada jalur inference yang
  memakainya.
- **Klaim kompresi atau kualitas.** Tidak ada perbandingan terhadap VQ
  biasa, k-means, atau codec lain. Format simpan v1 menyimpan bit `f32`
  sebagai teks (~15 KB untuk 3 × 16 × 30), bukan format terkompresi; ia
  hanya menjamin muat ulang yang sama persis, bukan ukuran berkas kecil.
- **Metadata di dalam tokenizer.** `codebook.vq` hanya berisi codebook;
  dataset, split, dan z-score tetap di `codebook.json` dan harus dicatat
  terpisah oleh pemakai artefak.

## Tahap B — hasil yang terukur

`jeumpa-ncm::predictor` berisi `NcmPredictor`, `train_codebooks`,
`LinearHead`, dan `MlpHead`. Rancangan yang diikuti:
`docs/ncm-stage-b.md`. Parameter gabungan yang terhitung: 530 (sintetis,
`d=4`) dan 3.472 (WDBC, `d=30`).

| Metrik (gabungan, rata-rata 10 seed) | Sintetis | WDBC |
|---|---:|---:|
| Accuracy | 0,7025 | 0,9509 |
| Brier | 0,4347 | 0,0866 |
| NLL | 0,7507 | 0,2277 |
| ECE | 0,0954 | 0,0542 |
| Coverage (nominal 0,90) | 0,9117 | 0,9263 |
| Selective risk | 0,2433 | 0,0382 |
| Exit rate | 0,689 | 0,474 |

Pembanding Gate 1/2 pada split yang sama: NLL 0,6709/0,1189, Brier
0,3951/0,0565, selective risk 0,2069/0,0202. NCM lebih buruk di luar satu
stderr pada Brier dan NLL kedua tugas, jadi Gate 4 **tidak lulus** dan
pekerjaan berhenti — bukan dilanjutkan dengan model lebih besar.

## Tes

`cargo test -p jeumpa-ncm` menjalankan tes unit tokenizer, tes unit
predictor, tes integrasi, dan 1 doctest:

- round-trip eksak ketika input adalah jumlah vektor codebook;
- menambah level menurunkan error pada fixture golden, tetapi **tidak
  dijamin** secara umum: bila level tambahan tidak punya pusat dekat residu
  nol, error bisa naik, dan ada tes kontraexample yang mengunci perilaku
  itu;
- kode stabil antar-panggilan, antar-thread, dan terhadap kode yang
  ditulis di tes (bukti antar-jalan);
- jarak kembar memilih indeks terkecil;
- level kedua benar-benar melihat residu level pertama;
- penolakan input non-finite (NaN, +∞, −∞), codebook non-finite,
  dimensi nol, level kosong, panjang vektor salah, panjang input salah,
  jumlah kode salah, dan kode di luar jangkauan;
- error rekonstruksi dilaporkan apa adanya untuk input di luar codebook;
- fixture golden cocok dengan encode di proses ini;
- tiga proses terpisah menghasilkan kode yang identik satu sama lain dan
  dengan fixture;
- decode lalu encode ulang mengembalikan kode yang sama;
- input finite yang jarak kuadratnya meluap ditolak dengan
  `DistanceOverflow` di debug maupun release, dan penjumlahan vektor yang
  meluap ditolak dengan `ReconstructionOverflow`;

- bukti tahap A cocok byte demi byte dengan
  `runs/008-ncm-tokenizer/metrics.json`, dijalankan di dua proses
  terpisah (`tests/evidence.rs`);
- replay lintas lingkungan (`runs/010-replay-cross/`): identik antar-versi
  rustc (1.88.0 vs 1.100.1) pada target yang sama, dan tokenizer identik
  di `wasm32-wasip1` maupun biner native `aarch64-unknown-linux-gnu`
  (qemu-user). Probabilitas predictor lintas target **tidak** bit-identik
  (libm berbeda; pada 10 seed di `runs/011-replay-drift/` semua medan
  keputusan tetap sama dengan selisih besaran maksimum 3,78e-4), jadi
  jangan klaim replay bit-exact lintas arsitektur untuk predictor;
- predictor deterministik antar-fitting, aturan exit menghormati τ dan m,
  dan pemilihan τ/m selalu berada di grid yang ditetapkan
  (`predictor::tests`).

Metrik tahap A ada di `runs/008-ncm-tokenizer/` dan tahap B di
`runs/004-ncm-baseline/` (kanonik; `runs/009-ncm-baseline/` adalah arsip
run pertama dengan angka per seed yang sama).
