# ADR-0003: GPU T4×2 di Kaggle, bukan TPU

- Status: diterima (direvisi 2026-12-04)
- Tanggal: 2026-11-28
- Prinsip: #3 dan #7

## Konteks
Kuota gratis: GPU 30 jam per minggu, TPU 20 jam. Batas model inti ≤40 juta
parameter adalah plafon, bukan target ukuran (ADR-0005); model awal harus
sekecil yang cukup menyelesaikan tugasnya. PyTorch di TPU memerlukan
`torch_xla`.

## Keputusan
Memakai GPU T4×2 untuk sesi training Kaggle, dan tetap memilih
konfigurasi model terkecil yang lulus gate-nya. GPU hanya dipakai bila
benchmark CPU menunjukkan kebutuhan, sesuai `docs/ops-kaggle.md`.

## Alternatif yang ditolak
- TPU v3-8 — kuotanya lebih kecil, `torch_xla` punya banyak jebakan, dan
  model sekecil ini tidak memanfaatkan TPU.
- CPU saja — tidak dipakai untuk sesi training Kaggle; baseline Gate 1–2
  dijalankan lokal di CPU tanpa GPU.

## Konsekuensi
Baik: kuota lebih besar, kode standar, waktu debugging kecil.
Buruk: sesi 9 jam membatasi, jadi butuh checkpoint agresif.
Yang harus diubah: harness training di `train/` wajib bisa melanjutkan dari
checkpoint yang cocok dengan model config, dataset revision, split manifest,
dan seed, sesuai bagian "Jika sesi terputus" di `docs/ops-kaggle.md`.

## Verifikasi
Sesi training pertama selesai di bawah `max_minutes` dengan checkpoint
yang cocok dengan model config, dataset revision, split manifest, dan seed.
Jika tidak ada sesi GPU yang dijalankan, ADR ini belum terverifikasi dan
tidak boleh diklaim lulus.

## Revisi 2026-12-04 — menyelaraskan dengan ADR-0005 dan ADR-0006

Teks asli menyebut "model target 25 sampai 40 juta parameter", merujuk
`runner.py`, dan memakai istilah "Gate 4a". Ketiganya tidak lagi berlaku:

- **Target ukuran.** ADR-0005 menetapkan ≤40 juta sebagai plafon gabungan
  untuk seluruh parameter neural dalam satu konfigurasi inference, bukan
  sasaran. Model awal harus sekecil yang cukup menyelesaikan tugas. Tidak
  ada angka target menengah yang ditetapkan.
- **`runner.py`.** Berkas itu tidak ada di repo. Training Python tinggal di
  `train/` (`seed_sweep.py`, `export_onnx.py`), dan prosedur sesi Kaggle
  beserta aturan resume ada di `docs/ops-kaggle.md`.
- **Gate 4a.** Tidak ada gate bernama itu di `docs/criteria.md`. **Gate 4**
  berarti Hierarchical/NCM dan bersifat opsional; tahap B ADR-0006 (NCM-2)
  adalah pekerjaan yang harus memenuhi gate tersebut. Gate yang sudah
  ditetapkan hanya Gate 0 sampai Gate 7.

Keputusan memakai GPU T4×2 alih-alih TPU tidak berubah oleh revisi ini.
