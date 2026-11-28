# Glosarium

Ditulis untuk dibaca malam ini, bukan untuk dihafal.

**Tensor** — kotak angka. Satu angka disebut skalar, sederet angka disebut
vektor, tabel angka disebut matriks, dan kalau lebih dari dua dimensi kita
memanggilnya tensor.

**Matmul** — mengalikan dua tabel angka dengan cara tertentu. Ini sekitar
90% dari seluruh pekerjaan AI.

**Attention** — cara model memutuskan bagian mana yang penting. Setiap kata
menimbang kata lain sebelum menentukan artinya.

**Parameter** — angka yang dipelajari model. Satu miliar parameter berarti
satu miliar angka.

**Kuantisasi** — menyimpan angka dengan presisi lebih rendah supaya model
mengecil. Q4 berarti 4 bit per angka, dari asalnya 32 bit.

**Ternary** — bobot hanya bernilai -1, 0, atau +1. Perkaliannya berubah
jadi penjumlahan, pengurangan, atau dilewati saja.

**Autoregressive** — menulis satu token per langkah, seperti mengetik.

**Non-autoregressive** — menulis banyak token sekaligus.

**VQ (vector quantization)** — mengubah vektor menjadi nomor indeks di buku
kode. Seperti menyebut "warna nomor tujuh" daripada "merah agak gelap".

**Residual** — sisa kesalahan. Lapisan berikutnya memperbaiki sisa itu,
bukan mengulang dari awal.

**Coarse-to-fine** — kasar dulu, detail kemudian. Seperti peta: negara,
lalu provinsi, lalu kota, lalu nama jalan.

**Kalibrasi** — apakah angka "70%" benar-benar terjadi 70% dari waktu.

**ECE** — ukuran seberapa salah kalibrasinya. Semakin kecil semakin jujur.
Di bawah 0,15 sudah cukup baik.

**Conformal prediction** — bukan satu jawaban, tapi satu set jawaban yang
dijamin memuat jawaban benar dengan probabilitas tertentu.

**Abstain** — model menolak menjawab karena tidak yakin. Ini fitur, bukan
kegagalan.

**Unbound** — input berada di luar wilayah yang pernah dilihat model.

**Speculative decoding** — model kecil menebak dengan cepat, model besar
memverifikasi. Kalau tebakannya diterima, waktu hemat tanpa mengubah hasil.

**Replay** — memutar ulang keputusan lama dan memastikan hasilnya identik.

**ONNX** — format berkas model yang portabel: satu berkas, bisa jalan di
Rust maupun di browser.
