# Run 007 — Laya sebagai pembanding eksternal

Tanggal: 2026-12-06 · Fase 4 tahap C · Status: **terukur pada fixture Gate 1**.

## Setup

- Paket `laya` 0.5.12, lisensi Apache-2.0, checkpoint
  `convaiinnovations/laya`.
- Parameter: **421,000,000** menurut model card checkpoint Inggris
  (tidak dihitung ulang di sini). Bobot tidak disimpan di repo dan tidak
  masuk jalur keputusan.
- Perangkat: CPU, `torch.set_num_threads(1)`, torch 2.15.0+cpu.
- Fixture: `runs/003-onnx-parity/fixture.json` (57 baris test WDBC),
  hash `67a3d2b70c1fc49a…`.
- Laya menerima teks, jadi tiap baris dikembalikan ke skala mentah memakai
  mean/std bundle lalu dirender. Tiga render yang ditetapkan sebelum run
  dilaporkan; tidak ada yang disetel pada baris test.

## Hasil

| Render | Accuracy | Brier | NLL | ECE | Kelas berbeda | Abstain |
|---|---:|---:|---:|---:|---:|---:|
| measurements | 0.4035 | 0.6891 | 0.9101 | 0.2891 | 1 | 0/57 |
| narrative | 0.4035 | 1.1266 | 2.1425 | 0.5684 | 1 | 0/57 |
| neutral | 0.4035 | 0.6846 | 0.9085 | 0.3409 | 1 | 0/57 |

Pembanding, dihitung dengan kode metrik yang sama:

| Pembanding | Accuracy | Brier | NLL | ECE |
|---|---:|---:|---:|---:|
| Logistic + temperature (referensi kalibrasi) | 0.9825 | 0.0198 | 0.0291 | 0.0184 |
| Logistic Gate 1 (tersimpan, belum dikalibrasi) | 0.9825 | 0.0243 | 0.0484 | — |
| Selalu menebak kelas mayoritas | 0.5965 | — | — | — |

Pilihan Laya per render: measurements: {'malignant': 57}; narrative: {'malignant': 57}; neutral: {'malignant': 57}. Prediction set yang dikembalikan kosong,
jadi coverage tidak dihitung dan tidak dibandingkan dengan conformal Gate 2.

## Uji asal kolaps

Render ketiga (`neutral`) membuang nama fitur, satuan, dan kalimat klinis:
tiap baris hanya berisi nomor kasus dan 30 nilai mentah. Pertanyaannya tetap
sama. Tujuannya memisahkan kolaps yang disebabkan gaya render dari kolaps yang
berasal dari model atau pertanyaannya.

- `measurements`: {'malignant': 57}
- `narrative`: {'malignant': 57}
- `neutral`: {'malignant': 57}

Render netral juga kolaps ke satu kelas, jadi kolaps ini tidak dapat dijelaskan oleh nama fitur, satuan, atau gaya kalimat; penyebabnya ada di luar format masukan.

Laya memperingatkan saat dijalankan bahwa checkpoint ini membawa temperature
tidak sah di luar rentang [0,5; 5] dan meminta confidence-nya dianggap belum
terkalibrasi. Peringatan itu dicatat apa adanya; ECE di atas menggambarkan
checkpoint yang dikirim, bukan kalibrasi yang sudah diperbaiki.

## Kesimpulan

Pada fixture ini Laya mengembalikan satu kelas saja pada 3 dari
3 render. Render netral juga kolaps ke satu kelas, jadi kolaps ini tidak dapat dijelaskan oleh nama fitur, satuan, atau gaya kalimat; penyebabnya ada di luar format masukan. Akurasi tiap render dibandingkan dengan baseline
pada tabel di atas; yang diukur adalah Laya apa adanya pada tugas yang tidak ia latih,
dengan masukan teks hasil render — bukan perkiraan kemampuan Laya pada
keputusan teks, dan bukan alasan untuk mempromosikannya ke jalur keputusan.

## Batas

- Satu fixture, satu seed, 57 baris test; selisih kecil tidak dapat
  disimpulkan, dan kolaps satu kelas tidak memberi kurva kalibrasi.
- Laya bukan pengklasifikasi tabular; ketiga render membuang konteks klinis
  dan urutan asli pengukuran. Render netral menunjukkan bahwa penghilangan
  nama fitur dan kalimat klinis tidak mengubah kolaps.
- Tidak ada perubahan pada jalur keputusan Jeumpa; Laya tetap pembanding.
