# Design — keputusan dan alasannya

## D1 · Nama Jeumpa
Bunga identitas Aceh. Kelopaknya membuka berlapis, persis cara kerja
model intinya. Nama tidak menyebut teknologi apa pun, jadi tetap benar
saat arsitekturnya berubah.

## D2 · Rust untuk inti, Python untuk training
Rust memberi satu binary, kecepatan, dan kemungkinan jalan di HP.
Python dipakai untuk training karena ekosistem data, tokenizer, dan
evaluasinya belum matang di Rust — dua minggu akan habis di dataloader,
bukan di arsitektur. Polanya: latih di Python, ekspor ke ONNX, jalankan
di Rust.

## D3 · Batas 40 juta parameter
Prinsip "bunga kecil di pohon besar". Kalau sebuah masalah menuntut lebih
dari itu, biasanya desainnya yang salah, bukan kurang GPU. Skala Sudoku
di paper NCM: tokenizer 14,9 juta ditambah generator 25,5 juta.

## D4 · Non-autoregressive sebagai inti
LLM menulis satu token per langkah. NCM membuka kelopak per lapis. Untuk
mesin yang harus murah di CPU, panjang jalur sequential lebih menentukan
daripada jumlah parameter.

## D5 · Keputusan dipisah dari bahasa
Menalar, memprediksi, memutuskan, dan mengeksekusi adalah empat hal
berbeda. LLM mengusulkan, Kronos memprediksi, head memutuskan, risk gate
mengeksekusi. Dipisah supaya ada tempat untuk berhenti.

## D6 · Abstain sebagai fitur utama
Sistem yang selalu menjawab adalah sistem yang tidak bisa dipercaya.
Tiga keluarannya: ya, tidak, dan tidak tahu.

## D7 · Kalibrasi dikerjakan sebelum arsitektur
Satu parameter suhu menurunkan ECE dari 0,466 ke 0,081 pada repo
rujukan. Itu perbaikan termurah di seluruh proyek. Kerjakan lebih dulu.

## D8 · ONNX di versi pertama, bukan GGUF
ONNX portabel ke browser dan ke Rust. GGUF adalah optimasi penyimpanan,
bukan fondasi, dan bisa ditambahkan nanti tanpa membongkar inti.

## D9 · Tidak memakai paket berlisensi nonkomersial
`vegaml-learn` memakai PolyForm Noncommercial. Bagian yang kita butuhkan
— melatih ulang lapisan keputusan di atas fitur beku — cukup beberapa
puluh baris regresi logistik, dan menulisnya sendiri membuat kita paham.

## D10 · Urutan yang boleh dikorbankan
Kalau waktu habis, yang dipotong berurutan: WASM, lalu Kronos, lalu agen,
lalu MBR decoding. Yang tidak pernah dipotong: tes, kalibrasi, abstain,
dan replay.
