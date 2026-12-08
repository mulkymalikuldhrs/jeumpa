# Glosarium

**Tensor** — wadah angka. Skalar satu angka, vektor deretan angka,
matriks tabel angka, tensor dapat memiliki banyak dimensi.

**Parameter** — angka yang dipelajari model. Batas Jeumpa menghitung
gabungan parameter neural yang aktif bersama, bukan per file.

**Logit** — skor mentah model sebelum diubah menjadi probabilitas.

**Probabilitas** — angka antara 0 dan 1 yang menyatakan peluang suatu
kejadian menurut model dan informasi yang tersedia.

**Distribusi probabilitas** — sekumpulan probabilitas untuk hasil yang
saling eksklusif; untuk klasifikasi jumlahnya 1.

**Confidence** — istilah yang sering dipakai untuk skor keyakinan model.
Confidence tidak otomatis sama dengan probabilitas kejadian yang
terkalibrasi.

**Calibration (kalibrasi)** — kesesuaian probabilitas prediksi dengan
frekuensi kejadian aktual pada kelompok prediksi yang sebanding. Jika
prediksi 0,7 terkalibrasi, kejadian terkait terjadi kira-kira 70% pada
kelompok prediksi sejenis.

**Temperature scaling** — metode sederhana yang mengubah skala logits
sebelum softmax untuk memperbaiki calibration tanpa melatih ulang
seluruh predictor.

**Brier Score** — rata-rata squared error antara distribusi probabilitas
dan label one-hot. Lebih rendah lebih baik; definisi multiclass harus
dinyatakan.

**NLL / Log Loss** — negative log likelihood probabilitas kelas benar.
Menghukum prediksi yang sangat yakin tetapi salah.

**ECE** — Expected Calibration Error. Ringkasan kesenjangan confidence
rata-rata dan akurasi dalam bin. Hasilnya bergantung pada metode binning.

**Reliability diagram** — grafik probabilitas prediksi dibanding
frekuensi aktual per bin.

**Uncertainty** — ketidakpastian prediksi. Dapat berasal dari noise data,
keterbatasan model, atau input yang berbeda dari data training.

**OOD / Unbound** — input di luar distribusi yang didukung model.

**Conformal prediction** — prosedur yang menghasilkan himpunan label
dengan coverage marginal di bawah asumsi tertentu. Bukan probabilitas
posterior untuk satu kelas dan bukan jaminan individual.

**Coverage** — proporsi label benar yang tercakup dalam prediction set
pada kumpulan evaluasi.

**Prediction set** — kumpulan label yang belum dapat dieliminasi oleh
prosedur conformal.

**Abstain** — model menolak memberikan keputusan ketika policy
ketidakpastian atau validitas input tidak terpenuhi.

**Selective risk** — tingkat kesalahan pada subset prediksi yang tidak
diabstain.

**Distribution shift** — perubahan distribusi data antara training dan
penggunaan/evaluasi.

**Leakage** — informasi yang seharusnya tidak tersedia saat prediksi
masuk ke fitur, training, atau evaluasi.

**ONNX** — format pertukaran model agar model hasil training Python
dapat dijalankan oleh runtime lain seperti Rust.

**Replay** — menjalankan ulang keputusan dengan input, model, dan
konfigurasi yang sama untuk memeriksa reproduksibilitas.

**NCM / Next-Concept Model** — tokenizer residual-VQ dan predictor
coarse-to-fine dengan early exit di `jeumpa-ncm`; jalur riset opsional,
bukan prasyarat probability-first. Generator konsep belum ada di snapshot
ini. Tahap B sudah diukur pada 10 seed dan dihentikan karena tidak
mengalahkan baseline Gate 1 (`runs/004-ncm-baseline/` adalah bukti
kanonik; `runs/009-ncm-baseline/` arsip run pertama dengan angka per seed
yang sama), jadi Gate 4 tetap terbuka. Definisi ini menggantikan sebutan "Non-autoregressive Concept
Model" yang sebelumnya dipakai di glosarium (ADR-0006).

**Residual VQ** — vector quantization bertingkat; setiap tahap
mengodekan sisa representasi dari tahap sebelumnya.
