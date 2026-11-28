# AGENTS.md — aturan proyek Jeumpa

Dokumen ini mengikat semua yang bekerja di repo ini, manusia maupun AI.

## Piagam

1. Keputusan sebelum penjelasan.
2. Berlapis, dan berhenti saat cukup.
3. Model kecil, sistem besar. Batas 40M.
4. Bisa diputar ulang persis, atau tidak dihitung.
5. Setiap tahap berguna — tulis untuk apa.
6. Tanpa server, tanpa akun, tanpa jaringan.
7. Tanpa angka, tanpa klaim.
8. Terbuka, tercatat, bisa diukir ulang.

## Aturan kerja

- Rust untuk inti, serving, dan agen. Python hanya di dalam `train/`.
- Setiap perubahan wajib lolos `cargo fmt`, `cargo clippy -- -D warnings`,
  dan `cargo test`.
- Jangan menambah dependensi tanpa satu paragraf alasan di ADR.
- Jangan menulis angka performa di dokumentasi tanpa bukti di `runs/`.
- Jangan menyentuh data uang nyata. Jangan menambah eksekusi otomatis.
- Jangan menyimpan model besar, data mentah, atau kredensial di repo.
- Kredensial hanya lewat Secrets — tidak pernah di kode, log, atau chat.
- Kamu boleh bilang "tidak tahu". Itu keluaran yang sah.

## Gate

Sebuah gate lulus hanya kalau kelimanya ada: tes hijau, angka tercatat,
USABLE.md ditulis, dijelaskan ke pemilik, dan pesan commit memuat angka.

## Bahasa

Kode dan komentar: Inggris singkat. Dokumentasi: Indonesia sederhana.
Penjelasan teknis: analogi dulu, rumus kemudian.
