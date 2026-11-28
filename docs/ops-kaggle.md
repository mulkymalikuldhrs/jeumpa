# Operasi Kaggle

## Sebelum sesi, lima menit

- [ ] Periksa sisa kuota GPU
- [ ] Pastikan `HF_TOKEN` ada di Kaggle Secrets
- [ ] Pastikan repo HF `jeumpa` sudah dibuat dan privat
- [ ] Buka manifest sesi: `runs/s1.manifest.yaml`
- [ ] Set accelerator ke **GPU T4 ×2**

## Menjalankan

- [ ] Impor notebook `.ipynb` lewat menu Kaggle
- [ ] Jalankan sel pertama: periksa kuota, token, dan repo
- [ ] Jalankan sel pekerjaan, biarkan 4 sampai 9 jam
- [ ] Jangan tutup tab; sesi berhenti kalau tab ditutup

## Sesudah sesi

- [ ] Periksa `metrics.jsonl` sudah terunggah
- [ ] Periksa checkpoint terakhir ada di HF
- [ ] Tulis `runs/<sesi>/REPORT.md` dari templat
- [ ] Salin angka penting ke `runs/<sesi>/metrics.json`
- [ ] Commit folder `runs/`
- [ ] Catat sisa kuota di `runs/QUOTA.md`

## Kalau sesi mati mendadak

Buka sesi baru dengan accelerator yang sama, jalankan notebook yang sama.
`runner.py` akan menemukan checkpoint terakhir di HF dan melanjutkan.
Jangan mengubah konfigurasi — melanjutkan dengan konfigurasi berbeda
berarti memulai percobaan baru.

## Aturan biaya

- Setiap pekerjaan punya `max_minutes`. Lewat batas: berhenti rapi,
  unggah, keluar.
- Pekerjaan yang checkpoint-nya sudah lengkap dilewati.
- Jangan menjalankan evaluasi yang bisa dikerjakan di CPU.
