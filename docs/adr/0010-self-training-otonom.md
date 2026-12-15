# ADR-0010 — Self-training otonom yang dibatasi gerbang data berlabel

- Status: diterima
- Tanggal: 2026-12-15
- Prinsip: #1, #5, #7, #8, #9

## Konteks

ADR-0005 menolak self-training dari output model yang belum diverifikasi
karena berisiko memperkuat kesalahan dan menyebabkan model collapse.
`docs/security.md` mencatat ancaman yang sama. Sejak Fase 6, `jeumpa-serve`
mencatat interaksi ke replay (`observations.jsonl`) dan menerima label asli
lewat `/feedback`, tetapi belum ada jalur yang melatih ulang dari data itu.
`TODO.md` Fase 6 meminta hal ini diukur, bukan diasumsikan.

Pemilik meminta sistem bisa belajar sendiri. Karena itu perlu aturan baru
yang membatasi self-training, bukan melarangnya tanpa jalan.

## Keputusan

Self-training diizinkan **hanya offline**, sebagai kandidat, dengan gerbang
promosi pada data berlabel asli:

1. Data latih datang dari replay `jeumpa-serve`. Baris berlabel memakai
   label asli; baris tanpa label hanya diberi label semu dari prediksi
   bundle yang sedang dilayani, dan hanya bila probabilitas teratas ada di
   atau di atas ambang keyakinan (bawaan 0,90). Jumlah baris berlabel semu
   dibatasi (bawaan satu kali jumlah baris berlabel).
2. Data evaluasi berlabel asli dipisahkan sebelum training dan tidak pernah
   masuk replay atau himpunan latih.
3. Bobot, suhu, dan statistik preprocessing dilipatih ulang offline. Server
   tidak mengubah bobot saat inference.
4. Kandidat hanya dipromosikan bila pada data evaluasi berlabel asli ia
   lebih baik dari bundle lama: Brier lebih rendah, NLL lebih rendah, dan
   ECE di bawah target 0,15.
5. Setiap jalan meninggalkan bukti di `runs/<sesi>/`: `metrics.json`,
   `monitor.log`, dan bundle kandidat. Hasil negatif dicatat apa adanya.
6. Rollback: bundle lama tidak disentuh sampai promosi disetujui; salinannya
   disimpan bila kandidat lolos.

Pelaksanaan: `./scripts/self-train.sh`, `crates/jeumpa-serve/examples/self_train.rs`,
dan `docs/self-training.md`.

## Alternatif yang ditolak

- Self-training online (bobot berubah saat inference) — melanggar
  `AGENTS.md` §9 dan tidak bisa direplay.
- Promosi otomatis tanpa data berlabel — tidak ada bukti model membaik.
- Promosi berdasarkan metrik pada baris berlabel semu — melingkar.

## Konsekuensi

Baik:
- Model bisa belajar dari pengalamannya sendiri tanpa tangan manusia di
  setiap langkah, dan tetap bisa diaudit.
- Kandidat yang lebih buruk ditolak oleh gerbang, bukan oleh kepercayaan.

Buruk:
- Kalau label asli sedikit atau model sudah di langit-langit data, gerbang
  akan terus menahan kandidat. Itu hasil yang sah, bukan kegagalan.
- Satu ambang keyakinan dan satu rasio label semu; belum ada pengukuran
  sensitivitasnya.
- Kandidat yang lolos gerbang masih perlu dipindahkan ke layanan oleh
  review; belum ada promosi otomatis.

## Bukti pertama

`runs/028-self-training/` (2026-12-15): 285 baris berlabel dan 227 tanpa
label dari split WDBC; 221 label semu dipakai; kandidat dievaluasi pada 57
baris test berlabel. Brier 0,023053 versus 0,019805, NLL 0,032529 versus
0,029052, ECE 0,018000 versus 0,018375, akurasi sama 0,982456. Gerbang
menahan kandidat; bundle layanan tetap `runs/002-wdbc-baseline`.

## Cara memverifikasi

1. Jalankan `./scripts/self-train.sh`; `metrics.json` harus memuat
   `decision.promote` sesuai ketiga syarat.
2. `candidate/model.json` lolos `schemas/model-bundle.schema.json` (diperiksa
   `train/export_onnx.py`) dan `jeumpa-serve` bisa memuatnya.
3. Baris evaluasi tidak ada di replay: `simulate` menulis `eval.jsonl`
   terpisah dan tidak mengirim baris test ke `Learning`.
4. Tidak ada kode inference yang memanggil pelatih: `self_train` hanya
   contoh offline, dipanggil skrip.
