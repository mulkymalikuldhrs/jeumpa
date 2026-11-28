# ADR-0002: Rust untuk inti, Python hanya untuk training

- Status: diterima
- Tanggal: 2026-11-28
- Prinsip: #3 dan #6

## Konteks
Targetnya jalan di CPU 8GB, HP, dan browser, tanpa server. Sementara itu
training butuh ekosistem data, tokenizer, dan evaluasi yang matang.

## Keputusan
Rust untuk inti, inference, serving, dan agen. Python hanya di `train/`.
Alurnya: latih di Python, ekspor ke ONNX, jalankan di Rust.

## Alternatif yang ditolak
- Semua Rust — ekosistem training belum siap; dua minggu habis di
  dataloader, bukan di arsitektur.
- Semua Python — sulit menjadi satu binary, sulit di HP dan WASM.

## Konsekuensi
Baik: satu binary, cepat, WASM mungkin.
Buruk: dua bahasa dan dua toolchain; butuh disiplin agar data tidak bocor
ke sisi Rust.
Yang harus diubah: ONNX sebagai kontrak antara keduanya.

## Verifikasi
Gate 3: apakah model hasil Python bisa dijalankan di Rust dengan keluaran
yang sama, galat di bawah 1e-5?
