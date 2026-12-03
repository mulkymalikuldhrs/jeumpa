# Design — keputusan dan alasannya

## D1 · Nama Jeumpa
Bungong Jeumpa adalah identitas Aceh. Nama tidak mengikat proyek pada
satu arsitektur sehingga tetap benar saat model berubah.

## D2 · Rust untuk inti, Python hanya untuk training
Rust dipakai untuk core, inference, dan serving. Python dipakai di
`train/` untuk ekosistem data, training, dan evaluasi. Model diekspor
melalui ONNX untuk dijalankan di Rust. Lihat ADR-0002.

## D3 · Batas gabungan 40 juta parameter
Batas berlaku untuk seluruh parameter neural yang dimuat bersama dalam
satu konfigurasi inference, bukan kuota terpisah per crate. Empat puluh
juta adalah plafon; model terkecil yang lolos evaluasi lebih disukai.
Kuantisasi tidak mengubah hitungan parameter.

## D4 · Probability-first
Bangun baseline probabilistik yang transparan sebelum arsitektur
kompleks. Brier Score, NLL, calibration, uncertainty, conformal, dan
abstain harus terukur sebelum NCM/Transformer menjadi inti. Lihat
ADR-0005.

## D5 · Prediksi dipisah dari keputusan
Predictor mengestimasi distribusi. Calibrator mengukur/memperbaiki
reliabilitas. Conformal menghasilkan set dengan asumsi yang dinyatakan.
Decision head menerapkan utility atau kriteria. Risk gate membatasi
tindakan downstream. Tidak satu pun boleh menyamarkan tanggung jawab
komponen lain.

## D6 · Bukan chatbot
Generasi bahasa bukan sasaran inti v1. Tidak ada LLM pada jalur
probability/decision. Penjelasan panjang dapat disediakan oleh sistem
terpisah di masa depan, tanpa menjadi dependensi keputusan.

## D7 · Abstain adalah keluaran sah
Model tidak harus selalu menjawab. Abstain dipicu oleh policy yang
dievaluasi, prediction set yang ambigu, input OOD, atau kualitas data
yang tidak memadai. Laporkan selective risk dan abstention rate.

## D8 · Kalibrasi sebelum kompleksitas
Kalibrator sederhana seperti temperature scaling menjadi baseline.
Kalibrasi tidak menjamin model akurat; Brier, NLL, ranking, reliability,
dan hasil per-subgroup tetap dilaporkan.

## D9 · ONNX sebelum format optimisasi lain
ONNX adalah kontrak awal Python → Rust. Format seperti GGUF hanya
dipertimbangkan jika ada kebutuhan dan benchmark, bukan fondasi.

## D10 · Dependensi dan lisensi
Dependensi baru memerlukan alasan, lisensi kompatibel, dan catatan ADR.
Jangan memakai paket nonkomersial yang tidak sesuai tujuan proyek.

## D11 · Kompleksitas harus membuktikan manfaat
Attention tetap opsi riset; snapshot ini belum memuat implementasinya.
NCM, Transformer, quantization, dan Kronos hanya dilanjutkan jika
benchmark held-out menunjukkan peningkatan atau trade-off yang
dibutuhkan.

## D12 · Training bukan self-modification produksi
Model dilatih offline. Bobot tidak berubah diam-diam saat inference.
Promosi membutuhkan evaluasi, versi artefak, approval, dan rollback.
