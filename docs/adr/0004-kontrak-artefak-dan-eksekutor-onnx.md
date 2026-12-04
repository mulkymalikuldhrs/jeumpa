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

## Revisi 2026-12-04 — MLP masuk kontrak v1

Kontrak v1 diperluas agar keluarga `mlp` bisa diekspor dan diuji
dengan jalur yang sama. Ini bukan perubahan format: bundle linear yang
ada tetap sah, `format_version` tetap 1, dan field baru hanya wajib
ketika `model.kind` adalah `mlp`.

- `model.kind` menerima `mlp`; `model.hidden_activation` (`relu`/`tanh`)
dan `model.selected_for_gate2` wajib untuk kind itu.
- `weights.layout` menerima `layers`, berisi `{values, bias}` per layer
dengan `values` berbentuk `outputs x inputs`; layer terakhir
mengeluarkan logits.
- Subset operator bertambah `Relu` dan `Tanh` (element-wise, bentuk
  dipertahankan) agar satu hidden layer bisa dieksekusi tanpa
  operator baru di luar itu.
- Graph tetap satu keluarga: `MatMul`/`Add` per layer, aktivasi setelah
  layer hidden, lalu `Div(temperature)` dan `Softmax(axis=1)`.

Alasan menolak `ort` tidak berubah: dua operator tambahan jauh lebih
murah daripada runtime C++ dan binary per platform. Konsekuensinya juga
tetap: model dengan operator lain (misalnya `Sigmoid`, `BatchNormalization`)
tetap ditolak.

## Revisi 2026-12-04 — kontrak ditegakkan di pipeline

Schema hanya berarti bila ada yang menjalankannya. `model.json` kini
divalidasi terhadap `schemas/model-bundle.schema.json` oleh
`train/validate_bundle.py`, yang dipanggil di dua titik:

- `train/export_onnx.py` menolak bundle yang tidak sah sebelum membaca
  bobotnya, sehingga field tak dikenal gagal di ekspor, bukan lolos;
- `scripts/parity.sh` menjalankannya sebelum dan sesudah ekspor.

Karena semua objek memakai `additionalProperties: false`, field baru
wajib ditambahkan ke schema lebih dulu. `--self-test` membuktikan
penolakan itu: field tak dikenal di akar, field tak dikenal di `model`,
tipe salah, dan field wajib yang hilang semuanya ditolak, sedangkan
bundle yang tercatat diterima.

Dependensi baru hanya di sisi Python: `jsonschema` 4.25.1 (MIT),
tercatat di `train/requirements.txt`. Eksekutor Rust tetap tanpa
dependensi, sesuai keputusan di atas.

Bukti: `runs/005-wdbc-mlp/parity.json` — 57 baris fixture yang sama
dengan kasus linear, 114 nilai, selisih maksimum 2,05e-12, argmax
identik 57/57, 530 parameter, eksekusi ulang identik. Model MLP juga
dicatat `selected_for_gate2: false` karena seleksi validasi memilih
regresi logistik; bundle ini ada untuk menguji kontrak, bukan untuk
mengklaim MLP lebih baik.
