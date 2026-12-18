# jeumpa-serve — USABLE

Status: **dapat dipakai untuk satu prediksi per baris, dari satu bundle,**
lewat CLI atau satu endpoint HTTP, dengan objek keputusan sesuai
`schemas/decision.schema.json`, pencatatan interaksi, checkpoint, dan
pemulihan model otomatis. TLS dan WASM belum ada.

Model **tidak** berubah bobot saat inference. Yang berjalan sendiri adalah
pengumpulan data dan pemulihan ke model yang pernah divalidasi; training
tetap offline (`AGENTS.md` §9).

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
{"model":"logistic_regression","kind":"softmax_regression","session":"002-wdbc-baseline","classes":["benign","malignant"],"probabilities":[2.4613577e-26,1],"prediction":"malignant","prediction_index":1,"temperature":0.3993583}
```

Probabilitas di bawah `1e-4` dicetak dengan eksponen (`2.4613577e-26`),
juga di `decide` dan di bentuk protokol HTTP.

### Keputusan terstruktur

`decide` memakai baris masukan yang sama, tetapi keluarannya objek
keputusan sesuai `schemas/decision.schema.json`. `predict --decision`
memberi keluaran yang sama persis, jadi satu perintah sudah cukup:

```bash
cargo run --release -p jeumpa-serve -- decide \
  --bundle runs/002-wdbc-baseline --json '{"features":[17.99,10.38,122.8,...]}'
# sama dengan:
cargo run --release -p jeumpa-serve -- predict --decision \
  --bundle runs/002-wdbc-baseline --json '{"features":[17.99,10.38,122.8,...]}'
```

Tanpa `--decision`, `predict` tetap mencetak bentuk pendek
(`probabilities`, `prediction`, `prediction_index`) yang dipakai endpoint
HTTP dan lapisan protokol. Bentuk pendek itu bukan objek keputusan dan
tidak lolos skema; tes `the_compact_predict_shape_is_not_the_decision_contract`
menjaganya supaya perbedaan itu tidak berubah diam-diam.

Keluaran yang benar-benar dicetak (baris WDBC pertama, 12 Desember 2026):

```json
{"prediction":{"type":"binary","classes":["benign","malignant"],"probabilities":[2.4613577e-26,1],"selected":"malignant"},"uncertainty":{"calibrated":false,"calibration_method":null,"prediction_set":["malignant"],"nominal_coverage":null,"unbound":false,"abstain":false,"reason_codes":[]},"decision":{"choice":"malignant","reason_code":"policy_satisfied"},"metadata":{"model":"logistic_regression@002-wdbc-baseline","config_hash":"b55a07de…","schema_version":"1","ms":0}}
```

- `probabilities` berasal dari graph bundle. `prediction_set` berisi satu
  kelas teratas karena belum ada kalibrator conformal untuk bundle ini;
  karena itu `calibrated` bernilai `false` dan `nominal_coverage` `null`.
- Policy mengikuti ambang `--threshold` (bawaan 0,60). Bila probabilitas
  teratas di bawah ambang, keluarannya `abstain: true`, `choice: null`, dan
  `reason_code: low_confidence`; distribusinya tetap dilaporkan.
- `--no-abstain` selalu menjawab, dengan `reason_code: abstain_disabled`,
  supaya keputusan yang dipaksa tetap terlihat.
- `metadata.config_hash` adalah SHA-256 `model.json` + `model.onnx`, dan
  `metadata.ms` adalah waktu prediksi yang diukur.
- Keluaran diperiksa terhadap skema sebelum dicetak. Bila kode dan skema
  berbeda, perintah gagal (kode 2) alih-alih mencetak dokumen tidak sah.
- Bukti validasi direkam: `./scripts/decision-schema.sh` menulis
  `runs/025-decision-schema/metrics.json`. Skrip itu memeriksa CLI `decide`,
  `predict --decision`, `POST /decision` (jawaban dan abstain), `POST
  /v1/decide`, 57 baris fixture, dan dua kontrol negatif. Hasil 14 Desember
  2026: 10 dari 10 pemeriksaan lolos terhadap `schemas/decision.schema.json`
  yang dibaca dari berkas (SHA-256 `14b1e572…`, salinan di binary identik).
- `--threshold` dan `--no-abstain` hanya berlaku bersama `--decision`; tanpa
  flag itu perintah menolak, supaya policy tidak diam-diam diabaikan.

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
`200` dengan objek JSON yang sama seperti keluaran CLI.

`POST /decision` memakai badan yang sama, tetapi balasannya objek keputusan
yang sudah diperiksa terhadap `schemas/decision.schema.json` — sama dengan
CLI `decide`. `POST /v1/decide` adalah nama berversi untuk balasan yang
sama; ia belum membaca envelope `state`/`question` dari `docs/api.md`.
Kunci `threshold` (0–1) dan `no_abstain` (bool) boleh ditambahkan di badan:

```bash
curl -s -X POST --data-binary \
  "$(printf '{"features":[%s],"threshold":0.9}' \
  "$(sed -n 2p data/wdbc/wdbc.csv | cut -d, -f2-)")" \
  http://127.0.0.1:8080/decision
```

Kode balasan:

| Kode | Sebab |
|---|---|
| 400 | JSON tidak sah, lebar fitur salah, bukan angka, policy tidak sah |
| 401 | kunci API hilang atau salah (hanya bila kunci API dinyalakan) |
| 404 | jalur selain `/predict` dan `/decision` |
| 405 | metode selain `POST` (balasan memuat `Allow: POST`) |
| 411 | `POST` tanpa `Content-Length` |
| 413 | badan lebih dari 1 MiB |

Server memakai `std::net` saja, tanpa dependensi baru, dan tidak membuka
koneksi keluar. Batas waktu baca dan tulis 5 detik. Setiap koneksi
dilayani di utasnya sendiri, lalu ditutup (`Connection: close`). Jumlah
utas tidak dibatasi. Jalur `--data` tetap serial karena mengubah bundle
dan menulis checkpoint.

### Kunci API

Bila server dipasang di host yang bisa dicapai mesin lain, nyalakan kunci
API. Setiap permintaan selain `GET /health` lalu harus membawa kunci:

```bash
cargo run --release -p jeumpa-serve -- serve \
  --bundle runs/002-wdbc-baseline --addr 0.0.0.0:8080 \
  --api-key "$(cat kunci.txt)"

curl -s -X POST -H "Authorization: Bearer $(cat kunci.txt)" \
  --data-binary "$(printf '{"features":[%s]}' \
  "$(sed -n 2p data/wdbc/wdbc.csv | cut -d, -f2-)")" \
  http://127.0.0.1:8080/predict
```

Kunci juga bisa datang dari variabel lingkungan `JEUMPA_API_KEY`, supaya
tidak terlihat di daftar proses. Dua bentuk kepala diterima:
`Authorization: Bearer <kunci>` dan `X-API-Key: <kunci>`. Tanpa kunci yang
cocok balasannya `401` dengan `WWW-Authenticate: Bearer`, dan badan
permintaan tidak diproses. `GET /health` tetap terbuka untuk pemeriksa
liveness host. Tanpa `--api-key` dan tanpa `JEUMPA_API_KEY`, endpoint tetap
terbuka seperti sebelumnya; server mencetak peringatan saat mulai.

Perbandingan kunci tidak berhenti di byte pertama yang berbeda, jadi isi
kunci tidak bocor lewat waktu jawab. Panjang kunci masih terlihat. Kunci
dikirim sebagai teks biasa, jadi tetap pakai TLS di depan server ini bila
lalu lintasnya melewati jaringan umum; TLS belum ada di server.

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
| `POST /v1/systemone` | System One, pertanyaan `choice` saja | Kev, Jev |
| `POST /api/chat` | Ollama chat, NDJSON | klien Ollama |
| `POST /api/generate` | Ollama generate, NDJSON | klien Ollama |
| `GET /api/tags` | daftar model | klien Ollama |
| `HEAD /` | probe `Ollama is running` | klien Ollama |
| `GET /api/version` | versi server | klien Ollama |
| `POST /api/show` | detail model (badan boleh kosong) | klien Ollama |
| `GET /health` | status | load balancer |
| `POST /feedback` | tambah label sebenarnya | hanya dengan `--data` |
| `GET /learn/status` | isi dataset, checkpoint, kesehatan | hanya dengan `--data` |

Jawabannya nama kelas dari bundle, bukan teks bebas. Ini bukan model
bahasa dan tidak memanggil LLM. Setiap balasan juga memuat objek `jeumpa`
berisi probabilitas, indeks, dan temperature.

Cara pasang di host, Docker, systemd, dan contoh `curl` per protokol ada
di [`docs/deploy.md`](../../docs/deploy.md).

## Belajar dari interaksi

Dengan `--data <dir>`, setiap prediksi dicatat menjadi satu baris dataset,
dan label sebenarnya bisa ditambahkan belakangan:

```bash
./target/release/jeumpa-serve serve --bundle runs/002-wdbc-baseline \
  --addr 127.0.0.1:8080 --data ./replay --checkpoint-every 200

curl -s -X POST --data-binary '{"features":[17.99,...],"label":"malignant"}' \
  http://127.0.0.1:8080/feedback
curl -s http://127.0.0.1:8080/learn/status
```

Isi direktori data:

| Berkas | Isi |
|---|---|
| `observations.jsonl` | satu baris per interaksi; kunci = hash FNV-1a 64 dari fitur |
| `conflicts.jsonl` | label kedua yang berbeda untuk fitur yang sama |
| `rejected.jsonl` | masukan atau baris rusak, beserta alasannya |
| `checkpoints/cp-*/` | salinan dataset + model + checksum |

Aturannya:

- Masukan tidak sah (lebar salah, NaN, label asing) ditolak sebelum menulis.
- Permintaan berulang dengan fitur sama dihitung `duplicate`, bukan baris baru.
- Label berbeda untuk fitur yang sama masuk `conflicts.jsonl`; label pertama
  tetap dipakai, jadi tidak ada baris yang saling bertentangan.
- Baris terpotong tidak merusak dataset: saat dibuka, baris itu dipindah ke
  `rejected.jsonl` dan berkasnya ditulis ulang.
- Checkpoint dibuat setiap `--checkpoint-every` baris baru (bawaan 200); yang
  disimpan paling banyak 5.
- Bila p95 latency di atas `--max-latency-ms` (bawaan 500) atau laju galat di
  atas `--max-error-rate` (bawaan 0,05) pada 20 permintaan terakhir atau
  lebih, server memulihkan model dari checkpoint terbaru yang checksum-nya
  cocok, lalu memuat ulang bundle. Checkpoint rusak dilewati.

Perintah CLI:

```bash
jeumpa-serve learn status     --bundle runs/002-wdbc-baseline --data ./replay
jeumpa-serve learn export     --bundle runs/002-wdbc-baseline --data ./replay --out train.jsonl
jeumpa-serve learn checkpoint --bundle runs/002-wdbc-baseline --data ./replay
jeumpa-serve learn restore    --bundle runs/002-wdbc-baseline --data ./replay [--checkpoint cp-...]
jeumpa-serve learn list       --bundle runs/002-wdbc-baseline --data ./replay
```

`export` menulis baris berlabel sebagai `{"format":"jeumpa-replay-v1",
"features":[...],"label":"...","prediction":"..."}` untuk training offline
di `train/`. Promosi model hasil training tetap lewat gate; server tidak
pernah mengubah bobot sendiri.

## Self-training otonom

`./scripts/self-train.sh` melatih ulang model dari replay interaksi tanpa
langkah manual, tetapi tidak pernah mengubah bundle yang sedang dilayani
sendiri. Empat langkah offline: `self_train simulate` menulis replay
(`observations.jsonl`) dari split WDBC; `self_train fit` melatih softmax
regression dari baris berlabel ditambah label semu (prediksi bundle lama
dengan probabilitas teratas ≥ 0,90); `train/export_onnx.py` membuat
`model.onnx` kandidat; `self_train judge` menilai bundle lama dan kandidat
pada baris test berlabel. Promosi hanya bila Brier dan NLL kandidat lebih
rendah dan ECE di bawah 0,15. Bila lolos, skrip menyalin kandidat ke
`promoted/` dan bundle lama ke `rollback/`; bila tidak, kandidat disimpan
sebagai bukti.

Hasil 15 Desember 2026 (`runs/028-self-training/`): replay 512 baris (285
berlabel, 227 tanpa label, 221 label semu dipakai); pada 57 baris test
kandidat mendapat Brier 0,023053 / NLL 0,032529 / ECE 0,018000 / akurasi
0,982456 versus bundle lama 0,019805 / 0,029052 / 0,018375 / 0,982456. Gerbang
menahan kandidat; bundle layanan tetap `runs/002-wdbc-baseline`. Rincian:
[`docs/self-training.md`](../../docs/self-training.md) dan ADR-0010.

Batas: satu dataset, satu split, 57 baris test; label semu dari model
sendiri sehingga hanya offline; ambang keyakinan dan rasio label semu belum
diukur sensitivitasnya; memindahkan kandidat yang lolos ke layanan masih
langkah review.

## Yang sudah dibuktikan tes

`cargo test -p jeumpa-serve` menjalankan 77 tes: 1 tes unit di `src/lib.rs`,
11 di `tests/cli.rs` (termasuk pemuatan bundle), 20 di `tests/compat.rs`,
8 di `tests/decide.rs`, 24 di `tests/http.rs`, dan 13 di `tests/learn.rs`.

Empat tes HTTP lewat soket sungguhan: satu melayani satu permintaan, satu
mengirim dua permintaan bersamaan dari dua klien, satu membuktikan koneksi
yang dibuka tetapi diam tidak menahan koneksi kedua, dan satu membuktikan
permintaan tanpa kunci API ditolak `401` sedang yang membawa kunci
diterima `200`.

Tes kunci API juga memeriksa: tanpa kunci `401` plus `WWW-Authenticate`;
`Authorization: Bearer` dan `X-API-Key` sama-sama diterima; kunci salah,
kunci terpotong, dan `Bearer` kosong ditolak; `GET /health` tetap `200`;
dan tanpa kunci yang dikonfigurasi endpoint tetap melayani.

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
22–24. `POST /decision`: balasan 200 lolos skema dan memuat `metadata`
    model, `config_hash` 64 heksadesimal, dan `schema_version`; `threshold`
    di badan memicu abstain dan `no_abstain` memaksa jawaban; `threshold`
    di luar 0–1, `no_abstain` bukan bool, baris salah, dan `GET` ditolak
    dengan kode yang benar.
25–37. Belajar dari interaksi: baris ganda dikenali; keadaan bertahan
    setelah dibuka ulang; label menimpa baris yang belum berlabel; label
    kedua menjadi konflik tanpa menimpa; masukan buruk tidak menulis apa
    pun; baris terpotong dikarantina saat dibuka; checkpoint menyalin model
    dan `restore` mengembalikannya; checkpoint ber-checksum rusak dilewati
    dan yang lebih lama dipakai; jendela kesehatan menandai latency dan
    galat; checkpoint otomatis mengikuti jumlah baris; `/predict` mencatat
    dan `/learn/status` melaporkannya; `/feedback` memberi label lewat HTTP;
    kedua rute itu menjawab 503 tanpa `--data`.

Semua tes memakai berkas yang sudah di-commit, bukan fixture sementara.

## Batas

- Satu keluarga artefak (v1: softmax regression dan MLP satu layer hidden),
  satu dataset publik (WDBC), satu bundle tercatat.
- Objek keputusan tersedia lewat CLI `decide`, `predict --decision`, dan
  `POST /decision`. `/predict` dan rute protokol lain tetap memakai bentuk
  pendek.
- Belum ada kalibrator conformal untuk bundle mana pun, jadi `prediction_set`
  selalu satu kelas dan `calibrated` selalu `false`. Policy abstain karena
  itu hanya memakai ambang probabilitas, bukan set conformal.
- Permintaan belum divalidasi terhadap skema JSON sendiri; baru keluarannya.
- HTTP-nya kecil: satu utas per koneksi tanpa batas jumlah, tanpa TLS,
  tanpa batas laju, dan tanpa pencatatan audit. Autentikasinya satu kunci
  API bersama untuk semua klien, bukan akun per pengguna.
- Protokol OpenAI, Anthropic, dan Ollama hanya dipenuhi sebagian: tidak ada
  token per token, tidak ada `tools`, tidak ada `logprobs`, dan tidak ada
  riwayat percakapan. Yang dibaca hanya satu baris JSON berisi fitur.
- Permintaan belum divalidasi terhadap skema JSON tersendiri; baru
  keluarannya. `/decision` menerima bentuk satu baris, bukan envelope
  `state`/`question` di `docs/api.md`.
- Latensi CLI sudah diukur (`runs/021-cli-latency/`): muat bundle p50
  0,082 ms, satu baris p50 0,0038 ms, satu proses penuh p50 3,2 ms pada
  host 4 core / 8 GiB. Latensi HTTP belum diukur.
- Dataset belajar berupa satu berkas JSONL tanpa indeks; status membaca
  ulang seluruh berkas saat dibuka, jadi belum diuji untuk jutaan baris.
- Pemulihan otomatis hanya mengembalikan model yang pernah di-checkpoint.
  Ia tidak melatih ulang model, dan belum menguji model yang lebih buruk
  dari checkpoint — itu tugas gate, bukan tugas server.
- `POST /feedback` memakai kunci API yang sama bila kunci dinyalakan, tetapi
  belum ada batas laju atau peran per pengguna; siapa pun yang memegang kunci
  bisa menambah data. Bila kunci tidak dinyalakan, pasang server di belakang
  proxy tepercaya.
- Jalur CLI `decide` sudah diuji tanpa jaringan: `./scripts/decision-offline.sh`
  menjalankannya di dalam `unshare -rn` dan keluar 0
  (`runs/022-decision-offline/`). Rute HTTP belum dijalankan di dalam ruang
  nama jaringan.
