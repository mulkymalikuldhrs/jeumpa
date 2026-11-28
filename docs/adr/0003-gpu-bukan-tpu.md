# ADR-0003: GPU T4×2 di Kaggle, bukan TPU

- Status: diterima
- Tanggal: 2026-11-28
- Prinsip: #3 dan #7

## Konteks
Kuota gratis: GPU 30 jam per minggu, TPU 20 jam. Model target 25 sampai 40
juta parameter. PyTorch di TPU memerlukan `torch_xla`.

## Keputusan
Memakai GPU T4×2, dan membatasi model agar muat dalam tiga sesi.

## Alternatif yang ditolak
- TPU v3-8 — kuotanya lebih kecil, `torch_xla` punya banyak jebakan, dan
  model sekecil ini tidak memanfaatkan TPU.
- CPU saja — generator 40 juta parameter butuh berhari-hari.

## Konsekuensi
Baik: kuota lebih besar, kode standar, waktu debugging kecil.
Buruk: sesi 9 jam membatasi, jadi butuh checkpoint agresif.
Yang harus diubah: `runner.py` wajib bisa melanjutkan sejak hari pertama.

## Verifikasi
Gate 4a: sesi pertama selesai di bawah 5 jam dengan checkpoint utuh di HF.
