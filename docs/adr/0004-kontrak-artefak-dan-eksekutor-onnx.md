# ADR-0004: Kontrak artefak model dan eksekutor ONNX terbatas

- Status: diterima
- Tanggal: 2026-12-03
- Prinsip: #1, #3, #5, #7

## Konteks

ADR-0002 menetapkan ONNX sebagai kontrak dari training Python ke inference
Rust. Gate 3 membutuhkan dua hal yang belum ada: bentuk artefak yang bisa
diperiksa (apa isinya, apa artinya, bagaimana versinya), dan jalur memuat
serta menjalankan model itu di Rust tanpa jaringan.

Pilihan yang tampak paling mudah adalah menambahkan crate `ort` (binding
ONNX Runtime C++). Itu memberi dukungan ONNX umum, tetapi membawa runtime
native, unduhan artefak saat build, dan binary per platform ke jalur
offline yang justru ingin dijaga sederhana.

## Keputusan

1. **Artefak adalah direktori bundle** berisi dua berkas:
   - `model.json` — metadata dan bobot, format `jeumpa-model-bundle`
     versi 1, schema `schemas/model-bundle.schema.json`;
   - `model.onnx` — graph eksekusi, opset 17, IR 8.
   Bobot ditulis dengan representasi f32 yang round-trip, sehingga graph
   memakai angka yang dilatih, bukan pendekatan desimal.
2. **Graph v1 hanya empat operator**: `MatMul` → `Add` → `Div` →
   `Softmax(axis=1)`, yaitu
   `probabilities = softmax((features @ W + b) / T)`.
   Input `features [batch, 30]`, output `probabilities [batch, 2]`.
   Temperature sengaja berada di dalam graph: keluaran artefak adalah
   probabilitas terkalibrasi, sama dengan yang dilaporkan Gate 2.
3. **Eksekutor Rust ditulis di repo** (`crates/jeumpa-onnx`): pembaca
   protobuf/JSON minimal tanpa dependensi, hanya operator di atas.
   Operator, tipe data, atau bentuk lain ditolak dengan error yang
   menyebut namanya, bukan didekati secara diam-diam.
4. **Ekspor dilakukan di Python** (`train/export_onnx.py`, sesuai
   ADR-0002): membaca bundle, membangun graph, memvalidasi dengan
   `onnx.checker`, menjalankan ONNX Runtime pada fixture, dan
   membandingkannya dengan perhitungan NumPy langsung dari bobot bundle.

## Alasan menolak `ort`

- Menambah runtime C/C++ dan binary per platform ke jalur offline
  (CPU 8 GB, HP, WASM) yang ingin tetap satu binary kecil.
- Build memerlukan unduhan artefak native, yang bertentangan dengan
  piagam offline dan membuat audit dependensi lebih berat.
- Untuk graph empat operator dengan 62 parameter, biaya itu tidak
  dibayar oleh manfaat apa pun yang terukur.

Konsekuensinya jelas: Jeumpa **tidak** mendukung ONNX secara umum.
Model yang membutuhkan operator lain akan gagal dengan pesan eksplisit.
Itu disengaja sampai ada model yang benar-benar membutuhkannya.

## Konsekuensi

Baik: nol dependensi di Rust, build deterministik, graph bisa diaudit
baris per baris, dan kegagalan selalu terlihat.

Buruk: subset operator kecil; setiap operator baru butuh implementasi
dan tes; tidak ada optimisasi atau fusion dari runtime pihak ketiga.

Yang harus diubah bila kebutuhan meluas: ADR baru yang menilai `ort`
atau `tract` secara eksplisit (ukuran binary, lisensi, platform,
hasil benchmark) sebelum dependensi ditambahkan.

## Verifikasi

`scripts/parity.sh` pada WDBC: 57 baris test, 114 nilai probabilitas,
selisih maksimum 1,19e-7 terhadap ONNX Runtime (toleransi 1e-5 dari
ADR-0002), argmax identik 57/57, dan eksekusi ulang menghasilkan output
yang sama persis. Bukti: `runs/003-onnx-parity/parity.json`.
