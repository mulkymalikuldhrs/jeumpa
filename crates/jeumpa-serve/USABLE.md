# jeumpa-serve — USABLE

Status: **dapat dipakai untuk satu prediksi per baris, dari satu bundle.**
Fase 6 baru dimulai; API HTTP, validasi keluaran terhadap JSON Schema, dan
WASM belum ada.

## Yang bisa dilakukan sekarang

Memuat bundle v1 (`model.json` + `model.onnx`) dan menilai **satu baris
fitur mentah**:

```bash
# satu baris JSON dengan 30 angka, dibaca dari data yang sudah di-commit
printf '{"features":[%s]}\n' "$(sed -n 2p data/wdbc/wdbc.csv | cut -d, -f2-)" \
  | cargo run --release -p jeumpa-serve -- predict --bundle runs/002-wdbc-baseline

# bentuk yang sama lewat argumen (array 30 angka)
cargo run --release -p jeumpa-serve -- predict \
  --bundle runs/002-wdbc-baseline --json '{"features":[17.99,10.38,122.8,...]}'
```

`--json` di atas hanya contoh bentuk; array-nya harus berisi tepat 30
angka. Perintah pertama adalah yang benar-benar dijalankan saat menulis
dokumen ini.

Keluaran: satu baris JSON.

```json
{"model":"logistic_regression","kind":"softmax_regression","session":"002-wdbc-baseline","classes":["benign","malignant"],"probabilities":[0.000000000000000000000000024613577,1],"prediction":"malignant","prediction_index":1,"temperature":0.3993583}
```

- `--json` berisi objek `{"features": [...]}` atau array angka langsung.
- Tanpa `--json`, satu baris tidak kosong dibaca dari standard input.
- Input salah (jumlah fitur, bukan angka, nilai tak hingga, bundle asing)
  menulis pesan ke stderr dan keluar dengan kode 2.
- `--help` dan `--version` tersedia.

## Yang sudah dibuktikan tes

`cargo test -p jeumpa-serve` menjalankan 10 tes:

1. Bundle tercatat dimuat: nama, jenis, sesi, 30 fitur, dua kelas, T.
2. Prediksi berupa distribusi: dua nilai, non-negatif, jumlah 1 (toleransi
   1e-5).
3. Preprocessing cocok dengan onnxruntime: baris fixture dipulihkan ke fitur
   mentah dengan mean/std bundle, lalu probabilitasnya dibandingkan dengan
   `runs/002-wdbc-baseline/python_reference.json` (selisih < 2e-4 pada baris
   yang tidak saturasi).
4. Lebar fitur salah ditolak dengan pesan yang menyebut 30.
5. Nilai NaN ditolak dan indeks fiturnya disebut.
6. Bundle dengan `format` asing ditolak.
7. CLI mencetak satu baris JSON yang sah; `prediction_index` sama dengan
   argmax.
8. CLI membaca dari standard input.
9. CLI menolak input buruk dengan kode keluar 2.
10. `--help` menyebut perintah `predict` dan `--bundle`.

Semua tes memakai berkas yang sudah di-commit, bukan fixture sementara.

## Batas

- Satu keluarga artefak (v1: softmax regression dan MLP satu layer hidden),
  satu dataset publik (WDBC), satu bundle tercatat.
- Keluaran belum divalidasi terhadap `schemas/decision.schema.json`; CLI ini
  memberi probabilitas dan kelas, bukan objek keputusan lengkap dengan
  abstain dan policy.
- Belum ada HTTP, konkurensi, batas waktu request, atau pencatatan audit.
- Latensi CLI belum diukur; angka latensi yang ada di `runs/` adalah untuk
  eksekutor ONNX, bukan untuk proses CLI.
- Tidak ada jaringan dan tidak ada LLM di jalur ini; itu sifat kode, bukan
  hasil uji isolasi jaringan untuk CLI.
