# USABLE — jeumpa-onnx

Status: Gate 3 lulus dengan batas (2026-12-04) — kontrak, parity,
replay lintas proses, latency/RAM, dan uji offline terukur. Bukti:
`runs/003-onnx-parity/parity.json` (linear), `runs/005-wdbc-mlp/parity.json`
(MLP), dan `runs/006-replay-latency-offline/` (replay, latency, RAM,
offline).

## Bisa

- Membaca `model.onnx` (protobuf ONNX) tanpa dependensi: `ModelProto`,
  `GraphProto`, `NodeProto`, `TensorProto`, `ValueInfoProto`, dan
  `OperatorSetIdProto`.
- Menjalankan graph dengan operator `MatMul`, `Add` (skalar, atau vektor
  pada dimensi terakhir), `Div`, `Relu`, `Tanh`, `Softmax(axis=1)`, dan
  `Identity`.
- Melaporkan `opset`, nama dan bentuk input/output, daftar operator, dan
  jumlah elemen inisialisasi (`parameter_count`).
- Menolak dengan error bernama: operator di luar subset, tensor yang tidak
  pernah diproduksi, tipe data selain `float32`, bentuk yang tidak cocok,
  batch kosong, dan model di atas 40 juta parameter.
- Membaca JSON minimal (`model.json`, fixture, referensi Python) untuk
  keperluan kontrak dan parity.

## Angka yang terukur (WDBC, split test 57 baris)

Dua bundle dievaluasi pada baris fixture yang sama:

| | Softmax regression | MLP `[30,16,2]` tanh |
|---|---:|---:|
| Parameter | 62 | 530 |
| Ukuran graph | 685 byte | 2775 byte |
| Selisih maksimum | **1,19e-7** | **2,05e-12** |
| Selisih rata-rata | 3,26e-9 | 1,80e-14 |
| Argmax identik | 57/57 | 57/57 |
| Akurasi test dari ONNX | 0,982456 | 0,964912 |

Keduanya opset 17 dan toleransi 1e-5; 114 nilai probabilitas dibandingkan
per kasus dengan ONNX Runtime 1.32.0.

Replay lintas proses (`scripts/gate3.sh`): dua proses terpisah per kasus
menghasilkan digest output yang sama persis, dengan hash model, config,
dan fixture tercatat di `runs/006-replay-latency-offline/`. Latency CPU
(host 2 vCPU/4 GiB, `--release`, 300 iterasi): p95 0,0136 ms (linear) dan
0,0698 ms (MLP) untuk batch 57 baris; p95 satu baris 0,00166/0,00311 ms.
Peak RAM 5.524 KB dan 6.176 KB dari `VmRSS` (host ini tidak mengekspos
`VmHWM`; sumbernya dicatat di `metrics.json`). Replay yang sama di dalam
`unshare -rn` menghasilkan output identik setelah probe TCP keluar gagal.

## Belum bisa

- ONNX umum: tidak ada `Gemm`, `Sigmoid`, `Concat`, `Reshape`, konvolusi,
  atau operator lain. Model di luar subset akan ditolak.
- Replay hanya diuji pada mesin dan binary yang sama; belum lintas
  arsitektur, compiler, atau versi runtime.
- Isolasi jaringan dibuktikan untuk jalur inference lewat network
  namespace (`unshare -rn`), bukan kebijakan firewall sistem.
- MLP didukung hanya untuk satu layer hidden dengan `tanh`/`relu`; belum
  ada arsitektur lebih dalam, dropout, atau `BatchNormalization`.
- Tidak ada dukungan `float16`, `int8`, atau tensor eksternal.

## Jangan dipakai untuk

- Mengklaim kompatibilitas ONNX secara umum.
- Menjalankan model pihak ketiga yang tidak melalui `train/export_onnx.py`.
- Menyimpulkan kualitas probabilitas: crate ini hanya mengeksekusi graph,
  kalibrasi dan batasnya tetap milik `jeumpa-decide` dan `runs/`.
