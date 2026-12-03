# Operasi training Kaggle

Kaggle GPU adalah opsi untuk training yang memang membutuhkan akselerasi,
bukan prasyarat untuk baseline kecil atau evaluasi.

## Sebelum sesi
- [ ] Pastikan eksperimen memiliki tujuan dan gate yang jelas.
- [ ] Pin dataset revision, SHA256, lisensi, dan split manifest.
- [ ] Pastikan `HF_TOKEN` berada di Kaggle Secrets bila checkpoint perlu diunggah.
- [ ] Pastikan repo Hugging Face `jeumpa` privat telah disiapkan bila diperlukan.
- [ ] Pilih GPU T4 ×2 hanya jika benchmark CPU menunjukkan kebutuhan.
- [ ] Tetapkan seed, config hash, `max_minutes`, dan checkpoint cadence.

## Urutan training probability-first
1. Jalankan baseline prior/logistic regression.
2. Jalankan small MLP hanya sebagai pembanding.
3. Simpan checkpoint dan training metrics.
4. Bekukan predictor sebelum fitting calibration.
5. Fitting calibrator pada probability-calibration split.
6. Fitting conformalizer pada conformal-calibration split.
7. Final test dijalankan terakhir dan tidak digunakan untuk tuning.
8. Simpan Brier, NLL, ECE, reliability data, coverage, set size, dan
   abstention/selective-risk metrics.

## Sesudah sesi
- [ ] Pastikan checkpoint/hash cocok dengan manifest.
- [ ] Simpan `metrics.json` dan `REPORT.md` di `runs/<session>/`.
- [ ] Simpan split manifest dan environment/version.
- [ ] Tulis `USABLE.md` untuk fase terkait.
- [ ] Jelaskan hasil negatif dan keterbatasan.
- [ ] Jangan mempromosikan model tanpa evaluasi dan rollback.

## Jika sesi terputus
Lanjutkan hanya dari checkpoint yang cocok dengan model config, dataset
revision, split manifest, dan seed. Perubahan salah satu unsur tersebut
membuat eksperimen baru.

## Aturan biaya
- Tetapkan `max_minutes`; hentikan dengan checkpoint aman ketika batas
  tercapai.
- Evaluasi yang bisa dilakukan CPU tidak perlu memakai GPU.
- Jangan menganggap kuota GPU tersedia sebelum memeriksa akun.
- Jangan menulis token ke output atau menyimpannya di repository.
