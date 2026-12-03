# USABLE — jeumpa-onnx

Status: kontrak artefak v1 dan parity Python↔Rust berjalan (2026-12-03).
Bukti: `runs/003-onnx-parity/parity.json` dan `metrics.json`.

## Bisa

- Membaca `model.onnx` (protobuf ONNX) tanpa dependensi: `ModelProto`,
  `GraphProto`, `NodeProto`, `TensorProto`, `ValueInfoProto`, dan
  `OperatorSetIdProto`.
- Menjalankan graph dengan operator `MatMul`, `Add` (skalar, atau vektor
  pada dimensi terakhir), `Div`, `Softmax(axis=1)`, dan `Identity`.
- Melaporkan `opset`, nama dan bentuk input/output, daftar operator, dan
  jumlah elemen inisialisasi (`parameter_count`).
- Menolak dengan error bernama: operator di luar subset, tensor yang tidak
  pernah diproduksi, tipe data selain `float32`, bentuk yang tidak cocok,
  batch kosong, dan model di atas 40 juta parameter.
- Membaca JSON minimal (`model.json`, fixture, referensi Python) untuk
  keperluan kontrak dan parity.

## Angka yang terukur (WDBC, split test 57 baris)

- Model: softmax regression, 62 parameter, opset 17, graph 625 byte.
- 114 nilai probabilitas dibandingkan dengan ONNX Runtime 1.32.0.
- Selisih absolut maksimum **1,19e-7** (toleransi 1e-5), rata-rata di
  bawah 1e-8, argmax identik 57/57, akurasi test 0,982456.
- Eksekusi ulang pada input yang sama menghasilkan output identik
  (`deterministic_rerun: true`).
- 14 tes unit di crate ini hijau.

## Belum bisa

- ONNX umum: tidak ada `Gemm`, `Relu`, `Concat`, `Reshape`, konvolusi,
  atau operator lain. Model di luar subset akan ditolak.
- Replay lintas proses dengan hash input/model/config, latency, dan peak
  RAM belum diukur.
- Uji isolasi jaringan belum dijalankan; crate ini memang tidak membuka
  socket, tetapi itu belum dibuktikan dengan tes.
- MLP belum diekspor; kontrak v1 hanya softmax regression.
- Tidak ada dukungan `float16`, `int8`, atau tensor eksternal.

## Jangan dipakai untuk

- Mengklaim kompatibilitas ONNX secara umum.
- Menjalankan model pihak ketiga yang tidak melalui `train/export_onnx.py`.
- Menyimpulkan kualitas probabilitas: crate ini hanya mengeksekusi graph,
  kalibrasi dan batasnya tetap milik `jeumpa-decide` dan `runs/`.
