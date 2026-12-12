# jeumpa-serve — USABLE

Status: **dapat dipakai untuk satu prediksi per baris, dari satu bundle,**
lewat CLI atau satu endpoint HTTP. Fase 6 baru dimulai; validasi keluaran
terhadap JSON Schema, banyak koneksi sekaligus, dan WASM belum ada.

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

## Endpoint HTTP

```bash
cargo run --release -p jeumpa-serve -- serve \
  --bundle runs/002-wdbc-baseline --addr 127.0.0.1:8080
curl -X POST --data-binary "$(printf '{"features":[%s]}' \
  "$(sed -n 2p data/wdbc/wdbc.csv | cut -d, -f2-)")" \
  http://127.0.0.1:8080/predict
```

`POST /predict` membawa satu baris JSON di badan permintaan. Balasannya
`200` dengan objek JSON yang sama seperti keluaran CLI. Kode lain:

| Kode | Sebab |
|---|---|
| 400 | JSON tidak sah, lebar fitur salah, bukan angka |
| 404 | jalur selain `/predict` |
| 405 | metode selain `POST` (balasan memuat `Allow: POST`) |
| 411 | `POST` tanpa `Content-Length` |
| 413 | badan lebih dari 64 KiB |

Server memakai `std::net` saja, tanpa dependensi baru, dan tidak membuka
koneksi keluar. Batas waktu baca dan tulis 5 detik. Satu koneksi dilayani
lalu ditutup (`Connection: close`).

## Protokol lain

Alat yang sudah ada bisa memanggil prediksi yang sama tanpa perubahan
kode. Semuanya membaca satu baris JSON berisi 30 angka dari teks masukan
(`prompt` atau isi pesan pengguna):

| Rute | Bentuk | Untuk |
|---|---|---|
| `POST /v1/chat/completions` | OpenAI chat, termasuk `stream: true` | OpenAI SDK, vLLM, llama.cpp |
| `POST /v1/completions` | OpenAI completions | vLLM, llama.cpp |
| `GET /v1/models` | daftar model | OpenAI SDK, vLLM |
| `POST /v1/messages` | Anthropic Messages | Anthropic SDK |
| `POST /api/chat` | Ollama chat, NDJSON | klien Ollama |
| `POST /api/generate` | Ollama generate, NDJSON | klien Ollama |
| `GET /api/tags` | daftar model | klien Ollama |
| `GET /health` | status | load balancer |

Jawabannya nama kelas dari bundle, bukan teks bebas. Ini bukan model
bahasa dan tidak memanggil LLM. Setiap balasan juga memuat objek `jeumpa`
berisi probabilitas, indeks, dan temperature.

Cara pasang di host, Docker, systemd, dan contoh `curl` per protokol ada
di [`docs/deploy.md`](../../docs/deploy.md).

## Yang sudah dibuktikan tes

`cargo test -p jeumpa-serve` menjalankan 33 tes: 11 di `tests/cli.rs`
(termasuk pemuatan bundle), 10 di `tests/http.rs`, dan 12 di
`tests/compat.rs`.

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
10. `--help` menyebut perintah `predict`, `serve`, dan `--addr`.
11. `serve` benar-benar melayani satu permintaan: tes memilih port bebas,
    menjalankan CLI, mengirim `POST /predict`, dan membaca balasan 200.
12–21. Endpoint HTTP: balasan 200 berisi satu objek JSON dengan
    probabilitas yang berjumlah 1; objeknya sama persis dengan keluaran
    CLI untuk masukan yang sama; array telanjang dan query string diterima;
    JSON rusak, lebar salah, `GET`, jalur asing, badan kebesaran, dan
    `POST` tanpa `Content-Length` dijawab dengan kode yang benar; satu tes
    bicara HTTP ke soket sungguhan di 127.0.0.1.

Semua tes memakai berkas yang sudah di-commit, bukan fixture sementara.

## Batas

- Satu keluarga artefak (v1: softmax regression dan MLP satu layer hidden),
  satu dataset publik (WDBC), satu bundle tercatat.
- Keluaran belum divalidasi terhadap `schemas/decision.schema.json`; CLI ini
  memberi probabilitas dan kelas, bukan objek keputusan lengkap dengan
  abstain dan policy.
- HTTP-nya kecil: satu koneksi pada satu waktu, tanpa TLS, tanpa autentikasi,
  tanpa batas laju, dan tanpa pencatatan audit.
- Protokol OpenAI, Anthropic, dan Ollama hanya dipenuhi sebagian: tidak ada
  token per token, tidak ada `tools`, tidak ada `logprobs`, dan tidak ada
  riwayat percakapan. Yang dibaca hanya satu baris JSON berisi fitur.
- Keluaran HTTP sama dengan CLI: probabilitas dan kelas, bukan objek
  keputusan lengkap dengan abstain dan policy.
- Latensi CLI dan HTTP belum diukur; angka latensi yang ada di `runs/`
  adalah untuk eksekutor ONNX.
- Tidak ada jaringan dan tidak ada LLM di jalur ini; itu sifat kode, bukan
  hasil uji isolasi jaringan untuk CLI.
