# Berkontribusi

Proyek ini kecil dan sengaja lambat. Sebelum menulis kode, baca `AGENTS.md`.

## Alur

1. Satu perubahan, satu tujuan.
2. Jalankan `./scripts/verify.sh`; wajib hijau.
3. Sertakan angka kalau perubahan menyentuh performa.
4. Tulis ADR kalau keputusanmu mengubah arsitektur.

## Yang selalu diterima

- Tes yang menemukan bug nyata
- Perbaikan dokumentasi yang membingungkan
- Angka benchmark dengan spek mesin lengkap
- Laporan bahwa sesuatu tidak bekerja

## Yang ditolak

- Klaim performa tanpa angka
- Dependensi baru tanpa alasan
- Perubahan yang membuat inti butuh jaringan
- Model di atas 40 juta parameter tanpa ADR
