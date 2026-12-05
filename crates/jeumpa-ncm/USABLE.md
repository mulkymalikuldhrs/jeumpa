# jeumpa-ncm — yang bisa dan tidak bisa

Tahap A ADR-0006: tokenizer residual-VQ deterministik untuk Next-Concept
Model. Belum ada predictor, belum ada generator, dan belum ada klaim
kualitas rekonstruksi.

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
  kode di luar jangkauan. Semua kegagalan adalah `VqError` yang menyebut
  level/entri/indeks, bukan default diam-diam.

## Determinisme

Kode untuk input yang sama selalu sama, tanpa syarat lingkungan:

- tidak ada RNG, jam, atau iterasi hash di jalur encode/decode;
- pencarian tetangga berjalan pada urutan indeks naik;
- jarak kembar dimenangkan indeks terkecil, diuji dengan codebook yang
  memuat tiga vektor identik;
- penjumlahan residu mengikuti urutan level yang tetap.

Tes mengunci hasilnya pada kode yang ditulis eksplisit (`[1, 0]`), lalu
mengulang encode di empat thread. Perubahan urutan pencarian akan
menggagalkan tes, bukan lolos sebagai "hasil baru".

Stabil antar-jalan diuji terpisah, karena panggilan berulang di satu
proses tidak membuktikannya:

- `data/golden-tokenizer.txt` memuat codebook 3 level, 8 input, dan kode
  harapan yang dihitung tangan (termasuk beberapa jarak kembar).
- Bin `ncm_codes` mencetak kode untuk fixture itu.
- `tests/stability.rs` menjalankan bin tersebut **tiga kali sebagai proses
  anak**, membandingkan stdout antar-proses dan dengan fixture, lalu
  menguji bahwa hasil `decode` di-encode ulang menjadi kode yang sama.

Perbedaan RNG, jam, alamat memori, atau urutan iterasi hash antar-jalan
akan muncul sebagai keluaran yang berbeda dan menggagalkan tes.

## Belum bisa

- **Melatih codebook.** Belum ada k-means atau residual k-means; codebook
  harus diberikan pemanggil. Karena itu tidak ada angka kualitas
  rekonstruksi yang diklaim.
- **Predictor coarse-to-fine dan early exit.** Itu tahap B, dan hanya
  dikerjakan bila ada bukti held-out.
- **Batas parameter gabungan.** Tokenizer ini codebook, bukan model
  neural; hitungan ≤40M untuk konfigurasi inference belum relevan di
  tahap ini.
- **Integrasi ONNX atau `jeumpa-decide`.** Belum ada jalur inference yang
  memakainya.
- **Klaim kompresi atau kualitas.** Tidak ada perbandingan terhadap VQ
  biasa, k-means, atau codec lain.

## Tes

`cargo test -p jeumpa-ncm` menjalankan 10 tes unit, 3 tes integrasi, dan
1 doctest:

- round-trip eksak ketika input adalah jumlah vektor codebook;
- menambah level tidak pernah memperbesar error rekonstruksi;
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
- decode lalu encode ulang mengembalikan kode yang sama.

Tidak ada metrik di `runs/` untuk tahap ini karena tidak ada klaim metrik
yang dibuat.
