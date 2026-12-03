# Kontrak artefak model — `jeumpa-model-bundle` v1

Dokumen ini adalah kontrak antara training Python dan inference Rust
(ADR-0002, ADR-0004). Artefak yang tidak memenuhi syarat di sini harus
ditolak saat ekspor atau saat dimuat; tidak ada pembacaan "best effort".

## Berkas dalam satu bundle

| Berkas | Wajib | Isi |
|---|---|---|
| `model.json` | ya | metadata, bobot, preprocessing, kalibrasi, deklarasi graph |
| `model.onnx` | ya | graph eksekusi, opset 17, IR 8 |

Hash kedua berkas dicatat **di luar** bundle (di `parity.json` dan
`metrics.json`), karena sebuah berkas tidak bisa memuat hash dirinya
sendiri. Bundle dianggap utuh hanya bila hash yang tercatat cocok dengan
berkas yang ada.

## `model.json`

`format` harus `jeumpa-model-bundle`; `format_version` harus `1`.
Schema lengkap: [`schemas/model-bundle.schema.json`](../schemas/model-bundle.schema.json).
Field yang tidak dikenal ditolak.

| Field | Arti |
|---|---|
| `created` | tanggal bundle dibuat (ISO 8601) |
| `session` | direktori `runs/<session>/` asal model |
| `task`, `label_definition` | tugas dan definisi label |
| `model.name`, `model.kind` | nama model dan keluarga; v1 hanya `softmax_regression` |
| `model.params` | jumlah parameter yang dipelajari (`features × classes + classes`) |
| `model.features`, `model.classes` | lebar input dan urutan kelas; urutan ini mengikat indeks probabilitas |
| `model.selected_on`, `model.selection_criterion` | split dan kriteria pemilihan model |
| `training.seed`, `training.config_sha256` | seed dan hash konfigurasi run |
| `training.dataset` | nama, path CSV, SHA256, lisensi dataset |
| `preprocessing.type` | `z-score` |
| `preprocessing.fit_split` | harus `train`; statistik dari split lain adalah kebocoran |
| `preprocessing.mean`, `preprocessing.std` | rata-rata dan simpangan baku populasi per fitur (f32) |
| `calibration.method` | `temperature_scaling` |
| `calibration.temperature` | skalar positif yang dipakai di dalam graph |
| `calibration.fit_split` | harus `probability_calibration` |
| `weights.layout` | `classes x features` |
| `weights.values` | `classes` baris, `features` kolom |
| `weights.bias` | `classes` nilai |
| `onnx` | deklarasi graph: path, opset, IR, nama dan bentuk input/output, daftar node |
| `limits` | batasan yang diketahui; tidak boleh kosong |

### Semantik skoring

Untuk satu baris fitur mentah `x`:

```
z   = (x - mean) / std
p   = softmax((z @ W^T + b) / T)
```

`preprocessing` dan `calibration` adalah bagian dari artefak: memakai
bobot tanpa keduanya menghasilkan probabilitas yang berbeda dan tidak
sah disebut keluaran model ini.

## `model.onnx`

Graph v1, dalam urutan ini:

```
features --MatMul(weights)--> logits
logits   --Add(bias)--------> biased
biased   --Div(temperature)--> scaled
scaled   --Softmax(axis=1)--> probabilities
```

- Inisialisasi: `weights` `[features, classes]` (transpos dari layout
  JSON), `bias` `[classes]`, `temperature` skalar f32.
- Input: `features`, `float32`, `["batch", features]`.
- Output: `probabilities`, `float32`, `["batch", classes]`, tiap baris
  non-negatif dan berjumlah 1 dalam toleransi `1e-5`.
- Hanya operator `MatMul`, `Add`, `Div`, `Softmax` (dan `Identity` di
  eksekutor) yang diterima. Operator lain adalah kesalahan, bukan
  peringatan.
- Tipe data tensor selain `float32` ditolak.

## Invarian yang diperiksa saat ekspor

`train/export_onnx.py` berhenti dengan kode bukan nol bila:

- `format`/`format_version` tidak sesuai, atau `model.kind` bukan
  `softmax_regression`;
- bentuk bobot tidak sama dengan `classes × features`, atau
  `model.params` tidak cocok dengan bentuk itu;
- ada bobot, bias, atau temperature yang tidak finite, atau `T ≤ 0`;
- panjang `mean`/`std` tidak sama dengan `features`;
- graph hasil ekspor tidak lolos `onnx.checker`;
- daftar node/nama input/output graph tidak sama dengan yang dideklarasikan
  di `onnx`;
- ONNX Runtime dan perhitungan NumPy dari bobot bundle berbeda lebih dari
  `1e-6`;
- ada probabilitas non-finite atau baris yang tidak berjumlah 1.

Saat dimuat di Rust, `jeumpa-onnx` juga menolak graph tanpa input/output,
operator di luar subset, tensor yang tidak pernah diproduksi, bentuk yang
tidak cocok, dan model di atas plafon 40 juta parameter.

## Determinisme dan hash

- Bobot JSON ditulis dengan representasi terpendek yang round-trip untuk
  `f32`; pembaca Python mengubahnya kembali ke `float32` tanpa kehilangan
  nilai.
- Dua eksekusi berturut-turut pada fixture yang sama harus identik bit
  per bit. `parity.json` mencatat `deterministic_rerun`.
- Bundle dianggap berubah bila `model.json` atau `model.onnx` berubah;
  hash keduanya dicatat di `python_reference.json`, `parity.json`, dan
  `metrics.json`.

## Cara menjalankan

```bash
./scripts/parity.sh
```

Urutannya: latih ulang model tercatat dan tulis bundle → tulis fixture
dari split test yang sama → ekspor ONNX dan referensi Python → jalankan
graph di Rust dan bandingkan. Hasil: `runs/003-onnx-parity/`.

## Batas v1

- Hanya softmax regression. MLP belum diekspor.
- Satu dataset publik (WDBC), satu seed, 57 baris test.
- Belum ada replay lintas proses, latency, peak RAM, atau uji isolasi
  jaringan. Artefak ini belum boleh dipakai untuk klaim performa runtime.
