# Menjalankan jeumpa-serve di host

`jeumpa-serve` adalah satu berkas biner tanpa dependensi jaringan keluar.
Ia memuat satu bundle model v1 lalu melayani prediksi lewat HTTP.

## Di host, tanpa Docker

```bash
cargo build --release -p jeumpa-serve
./target/release/jeumpa-serve serve \
  --bundle runs/002-wdbc-baseline \
  --addr 0.0.0.0:8080
```

`--addr 0.0.0.0:8080` membuat server bisa dipanggil dari mesin lain.
Bawaan `127.0.0.1:8080` hanya menerima sambungan dari mesin itu sendiri.

Cek hidup:

```bash
curl -s http://127.0.0.1:8080/health
# {"status":"ok","model":"logistic_regression-002-wdbc-baseline"}
```

## Dengan Docker

```bash
docker build -t jeumpa-serve .
docker run --rm -p 8080:8080 jeumpa-serve
```

Image akhir hanya berisi biner, bundle, dan Debian slim. Tahap build butuh
jaringan untuk crates.io; tahap jalan tidak.

## Sebagai layanan systemd

```ini
[Unit]
Description=jeumpa-serve
After=network.target

[Service]
ExecStart=/opt/jeumpa/jeumpa-serve serve --bundle /opt/jeumpa/bundle --addr 0.0.0.0:8080
User=jeumpa
Restart=on-failure
NoNewPrivileges=true
ProtectSystem=strict
PrivateTmp=true

[Install]
WantedBy=multi-user.target
```

## Rute

| Rute | Metode | Bentuk | Untuk |
|---|---|---|---|
| `/predict` | POST | objek Jeumpa | pemakaian langsung |
| `/decision` | POST | objek keputusan (`schemas/decision.schema.json`) | keputusan dengan policy |
| `/v1/decide` | POST | objek keputusan yang sama, nama berversi | klien yang memakai `/v1` |
| `/v1/chat/completions` | POST | OpenAI chat | OpenAI SDK, vLLM, llama.cpp |
| `/v1/completions` | POST | OpenAI completions | vLLM, llama.cpp |
| `/v1/models` | GET | daftar model | OpenAI SDK, vLLM |
| `/v1/messages` | POST | Anthropic Messages | Anthropic SDK |
| `/v1/systemone` | POST | System One (pertanyaan `choice`) | Kev, Jev |
| `/api/chat` | POST | Ollama chat | klien Ollama |
| `/api/generate` | POST | Ollama generate | klien Ollama |
| `/api/tags` | GET | daftar model | klien Ollama |
| `/` | HEAD | `Ollama is running` | probe Ollama CLI |
| `/api/version` | GET | versi server | `ollama` CLI |
| `/api/show` | POST | detail model (badan boleh kosong) | `ollama show` |
| `/health` | GET | status | load balancer |
| `/feedback` | POST | tambah label sebenarnya | hanya dengan `--data` |
| `/learn/status` | GET | isi dataset dan kesehatan | hanya dengan `--data` |

Semua rute membaca **satu baris JSON berisi 30 angka** dari teks masukan:
`{"features": [...]}` atau array angka langsung. Untuk rute chat, baris itu
ditaruh di isi pesan pengguna. Untuk `completions` dan `generate`, di
`prompt`.

Jawabannya selalu nama kelas dari bundle, bukan teks bebas. Ini bukan model
bahasa: tidak ada generasi teks, dan tidak ada panggilan LLM. Tiga rute
Ollama tambahan (`HEAD /`, `GET /api/version`, `POST /api/show`) membuat
`ollama list`, `ollama show`, dan `ollama run` tidak gagal karena rute yang
hilang; ketiganya diuji lewat tes HTTP di `crates/jeumpa-serve/tests/compat.rs`,
bukan dengan biner Ollama.

## Contoh per protokol

```bash
ROW=$(sed -n 2p data/wdbc/wdbc.csv | cut -d, -f2-)

# Jeumpa langsung
curl -s -X POST --data-binary "{\"features\":[$ROW]}" \
  http://127.0.0.1:8080/predict

# OpenAI chat
curl -s -X POST http://127.0.0.1:8080/v1/chat/completions \
  -H 'Content-Type: application/json' \
  -d "{\"model\":\"jeumpa\",\"messages\":[{\"role\":\"user\",\"content\":\"[$ROW]\"}]}"

# Anthropic Messages
curl -s -X POST http://127.0.0.1:8080/v1/messages \
  -H 'Content-Type: application/json' \
  -d "{\"model\":\"jeumpa\",\"max_tokens\":8,\"messages\":[{\"role\":\"user\",\"content\":\"[$ROW]\"}]}"

# Ollama
curl -s -X POST http://127.0.0.1:8080/api/generate \
  -H 'Content-Type: application/json' \
  -d "{\"model\":\"jeumpa\",\"prompt\":\"[$ROW]\",\"stream\":false}"
```

Dengan SDK Python:

```python
from openai import OpenAI

client = OpenAI(base_url="http://127.0.0.1:8080/v1", api_key="not-needed")
reply = client.chat.completions.create(
    model="jeumpa",
    messages=[{"role": "user", "content": "[17.99,10.38,122.8,...]"}],
)
print(reply.choices[0].message.content)   # malignant
```

```python
import anthropic

client = anthropic.Anthropic(base_url="http://127.0.0.1:8080", api_key="not-needed")
reply = client.messages.create(
    model="jeumpa",
    max_tokens=8,
    messages=[{"role": "user", "content": "[17.99,10.38,122.8,...]"}],
)
print(reply.content[0].text)              # malignant
```

Kunci API tidak diperiksa. Taruh server di belakang reverse proxy bila
butuh TLS, kunci, atau batas laju.

## Mencatat interaksi dan memulihkan model

Tambahkan `--data <dir>` dan server mencatat setiap prediksi. Model tidak
berubah bobot; yang berjalan sendiri adalah pengumpulan data, checkpoint,
dan pemulihan ke model yang pernah divalidasi.

```bash
./target/release/jeumpa-serve serve \
  --bundle runs/002-wdbc-baseline \
  --addr 0.0.0.0:8080 \
  --data /var/lib/jeumpa/replay \
  --checkpoint-every 200 \
  --max-latency-ms 500 \
  --max-error-rate 0.05
```

| Flag | Bawaan | Arti |
|---|---:|---|
| `--data` | mati | direktori dataset dan checkpoint |
| `--checkpoint-every` | 200 | checkpoint tiap sekian baris baru; `0` mematikan |
| `--max-latency-ms` | 500 | ambang p95 latency untuk pemulihan |
| `--max-error-rate` | 0,05 | ambang laju galat untuk pemulihan |

Memberi label dan melihat status:

```bash
ROW=$(sed -n 2p data/wdbc/wdbc.csv | cut -d, -f2-)
curl -s -X POST --data-binary "{\"features\":[$ROW],\"label\":\"malignant\"}" \
  http://127.0.0.1:8080/feedback
curl -s http://127.0.0.1:8080/learn/status
```

Isi direktori: `observations.jsonl` (satu baris per interaksi),
`conflicts.jsonl` (label kedua yang berbeda), `rejected.jsonl` (masukan
buruk beserta alasan), dan `checkpoints/cp-*/` (dataset + model + checksum).
Perintah `jeumpa-serve learn status|export|checkpoint|restore|list` bekerja
pada direktori yang sama; `export` menulis baris berlabel untuk training
offline.

Pemulihan otomatis berjalan setelah satu permintaan selesai: bila 20
sampel terakhir melewati ambang latency atau galat, server memakai
checkpoint terbaru yang checksum-nya cocok, menulis ulang
`model.json`/`model.onnx` secara atomik, dan memuat ulang bundle. Checkpoint
rusak dilewati; yang lebih lama dipakai.

## Aliran bertahap

`stream: true` didukung sebagai satu potongan:

- `/v1/chat/completions` mengirim dua kejadian `data:` lalu `data: [DONE]`
  dengan tipe `text/event-stream`.
- `/api/chat` dan `/api/generate` mengirim dua baris NDJSON, yang terakhir
  `done: true`.

Tidak ada token per token, karena jawabannya satu kelas.

## Batas

- Setiap koneksi dilayani di utasnya sendiri, jadi beberapa koneksi
  berjalan bersamaan. Jumlah utas tidak dibatasi; server ini untuk satu
  host kecil. Jalur `--data` tetap serial karena mengubah bundle.
- Satu permintaan per koneksi; koneksi ditutup setelah balasan.
- Batas waktu baca dan tulis 5 detik per koneksi.
- Badan permintaan dibatasi 1 MiB, karena agen mengirim system prompt panjang.
- Tanpa TLS, tanpa batas laju, tanpa pencatatan audit. Autentikasinya satu
  kunci API bersama yang opsional (`--api-key` atau `JEUMPA_API_KEY`): bila
  dinyalakan, semua jalur selain `GET /health` butuh
  `Authorization: Bearer <kunci>` atau `X-API-Key: <kunci>`, dan yang salah
  dijawab `401`. Ini juga berlaku untuk `/feedback`. Karena kuncinya dikirim
  sebagai teks biasa, pasang TLS di depannya bila lalu lintas melewati
  jaringan umum.
- Objek keputusan sesuai `schemas/decision.schema.json` tersedia lewat CLI
  `jeumpa-serve decide`, `predict --decision`, dan `POST /decision`. Ketiganya
  memeriksa keluarannya terhadap skema sebelum mencetak atau mengirim.
  `/predict` dan rute protokol lain tetap mengembalikan probabilitas dan
  kelas saja.
- Latensi HTTP sudah diukur di `runs/029-http-latency/` pada host gVisor
  4 core / 8 GiB, bundle WDBC: satu permintaan `/predict` p50 0,864 ms dan
  `/decision` p50 0,928 ms; dua permintaan bersamaan p50 1,410 ms dan
  1,800 ms per permintaan. Itu bukan batas produksi dan belum mencakup
  keep-alive, TLS, atau lebih dari dua klien. Latensi CLI ada di
  `runs/021-cli-latency/`.
