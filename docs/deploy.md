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
| `/v1/chat/completions` | POST | OpenAI chat | OpenAI SDK, vLLM, llama.cpp |
| `/v1/completions` | POST | OpenAI completions | vLLM, llama.cpp |
| `/v1/models` | GET | daftar model | OpenAI SDK, vLLM |
| `/v1/messages` | POST | Anthropic Messages | Anthropic SDK |
| `/api/chat` | POST | Ollama chat | klien Ollama |
| `/api/generate` | POST | Ollama generate | klien Ollama |
| `/api/tags` | GET | daftar model | klien Ollama |
| `/health` | GET | status | load balancer |

Semua rute membaca **satu baris JSON berisi 30 angka** dari teks masukan:
`{"features": [...]}` atau array angka langsung. Untuk rute chat, baris itu
ditaruh di isi pesan pengguna. Untuk `completions` dan `generate`, di
`prompt`.

Jawabannya selalu nama kelas dari bundle, bukan teks bebas. Ini bukan model
bahasa: tidak ada generasi teks, dan tidak ada panggilan LLM.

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

## Aliran bertahap

`stream: true` didukung sebagai satu potongan:

- `/v1/chat/completions` mengirim dua kejadian `data:` lalu `data: [DONE]`
  dengan tipe `text/event-stream`.
- `/api/chat` dan `/api/generate` mengirim dua baris NDJSON, yang terakhir
  `done: true`.

Tidak ada token per token, karena jawabannya satu kelas.

## Batas

- Satu koneksi dilayani pada satu waktu; tidak ada kumpulan utas.
- Batas waktu baca dan tulis 5 detik per koneksi.
- Badan permintaan dibatasi 1 MiB, karena agen mengirim system prompt panjang.
- Tanpa TLS, tanpa autentikasi, tanpa batas laju, tanpa pencatatan audit.
- Keluaran belum divalidasi terhadap `schemas/decision.schema.json`.
- Latensi dan RAM untuk jalur HTTP belum diukur; angka di `runs/` milik
  eksekutor ONNX.
