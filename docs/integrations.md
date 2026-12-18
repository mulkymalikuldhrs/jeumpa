# Menyambung alat lain ke jeumpa-serve

Catatan ini berisi langkah yang **benar-benar dijalankan** pada 2026-12-12
di mesin uji, dengan `jeumpa-serve` melayani `runs/002-wdbc-baseline` di
`http://127.0.0.1:8080`. Ketiga alat menjawab `malignant` untuk baris
pertama WDBC.

Yang perlu diingat: `jeumpa-serve` bukan model bahasa. Ia membaca satu
baris JSON berisi 30 angka dari prompt atau isi pesan, lalu menjawab dengan
nama kelas. Agen yang mengharapkan percakapan bebas akan menerima satu kata
saja.

## opencode 1.19.6

Pasang:

```bash
bun add -g opencode-ai      # atau: npm i -g opencode-ai
```

Berkas `~/.config/opencode/opencode.json`:

```json
{
  "$schema": "https://opencode.ai/config.json",
  "provider": {
    "jeumpa": {
      "npm": "@ai-sdk/openai-compatible",
      "name": "Jeumpa",
      "options": { "baseURL": "http://127.0.0.1:8080/v1", "apiKey": "not-needed" },
      "models": { "jeumpa": { "name": "Jeumpa predict" } }
    }
  }
}
```

Jalankan:

```bash
opencode run --model jeumpa/jeumpa "predict this row: [17.99,10.38,...]"
# malignant
```

Catatan: bentuk `"providers"` (jamak) dengan `package` dan `settings` dari
halaman dokumentasi menghasilkan `Unexpected server error` di versi ini.
Bentuk `"provider"` (tunggal) dengan `npm` dan `options` berhasil.

## NullClaw 2026.5.29

Pasang:

```bash
curl -sL -o ~/.local/bin/nullclaw \
  https://github.com/nullclaw/nullclaw/releases/download/v2026.5.29/nullclaw-linux-x86_64.bin
chmod +x ~/.local/bin/nullclaw
nullclaw onboard
```

Konfigurasi:

```bash
nullclaw config set models.providers.jeumpa \
  '{"type":"openai-compatible","base_url":"http://127.0.0.1:8080/v1","api_key":"not-needed"}'
nullclaw config set agents.defaults.model.primary jeumpa/jeumpa
```

Jalankan:

```bash
nullclaw agent -m "predict this row: [17.99,10.38,...]"
# malignant
```

## ZeroClaw 0.9.0

Pasang:

```bash
curl -sL -o /tmp/zc.tar.gz \
  https://github.com/zeroclaw-labs/zeroclaw/releases/download/v0.9.0/zeroclaw-x86_64-unknown-linux-gnu.tar.gz
tar xzf /tmp/zc.tar.gz -C ~/.local/bin zeroclaw
```

Konfigurasi (tanpa terminal, jadi tanpa `quickstart`):

```bash
zeroclaw config set providers.models.custom.jeumpa.uri http://127.0.0.1:8080/v1
zeroclaw config set providers.models.custom.jeumpa.model jeumpa
zeroclaw config init risk_profiles.default
zeroclaw config init agents.jeumpa
zeroclaw config set agents.jeumpa.model_provider custom.jeumpa
zeroclaw config set agents.jeumpa.risk_profile default
```

Jalankan:

```bash
zeroclaw agent -a jeumpa -m "predict this row: [17.99,10.38,...]"
# malignant
```

Catatan: `zeroclaw config set ...api_key` meminta input tersembunyi dan
gagal tanpa terminal. Kunci tidak dipakai server ini, jadi lewati saja.
ZeroClaw mengirim system prompt sekitar 64 KB; batas badan `jeumpa-serve`
karena itu dinaikkan dari 64 KiB ke 1 MiB, dan pencarian fitur sekarang
memeriksa semua pesan, bukan hanya pesan terakhir.

## System One — Kev dan Jev

Kev (Apache-2.0, `jaredpalmer/kev`) dan Jev (TypeSafe) berbicara protokol
System One: satu `state` berisi teks, beberapa pertanyaan bertipe `noul`,
`choice`, atau `score`, lalu balasan berisi probabilitas per pilihan.
`jeumpa-serve` sekarang menerima `POST /v1/systemone` dengan bentuk yang
sama. Ini pasangan yang wajar: keduanya menjawab dengan probabilitas, bukan
teks.

```bash
curl -s http://127.0.0.1:8080/v1/systemone -d '{
  "model": "jev-latest",
  "state": "[17.99,10.38,122.8,1001,0.1184,0.2776,0.3001,0.1471,0.2419,0.07871,1.095,0.9053,8.589,153.4,0.006399,0.04904,0.05373,0.01587,0.03003,0.006193,25.38,17.33,184.6,2019,0.1622,0.6656,0.7119,0.2654,0.4601,0.1189]",
  "questions": {
    "diagnosis": {
      "type": "choice",
      "instructions": "Which class is this row?",
      "criteria": { "choices": ["benign", "malignant"] }
    }
  }
}'
# {"model":"logistic_regression-002-wdbc-baseline","answers":{"diagnosis":{"type":"choice",
#   "choice":"malignant","confidence":1,
#   "probabilities":{"benign":2.4613577e-26,"malignant":1}}},...}
# Jawaban di atas dicatat 2026-12-12 dari server yang sama; angkanya ekstrem
# karena baris ini jauh di luar skala train untuk model 62 parameter.
```

Batasnya jelas:

- Hanya pertanyaan `choice` yang dijawab. `noul`, `score`, dan `box`
  dijawab `400` dengan `{"detail": ...}`, karena pilihan `true`/`false`
  atau rubrik skor tidak bisa dibaca dari 30 angka fitur.
- Nama pilihan pada `criteria` harus sama dengan kelas bundle (tanpa beda
  huruf besar-kecil). Bila hanya sebagian kelas disebut, probabilitas
  dinormalkan ulang atas kelas yang disebut.
- `state` harus berupa teks berisi satu baris JSON angka fitur. `state`
  berbentuk objek atau array belum dibaca.
- `usage` melaporkan 30 token masuk (satu per angka) dan jumlah pertanyaan
  sebagai token keluar. Itu hitungan kasar, bukan tokenizer.

Klien yang bisa mengatur alamat dasar System One cukup diarahkan ke
`http://127.0.0.1:8080/v1`; nama model yang dipakai adalah
`logistic_regression-002-wdbc-baseline`.

Belum ada perbandingan angka dengan Kev atau Jev. Keduanya butuh unduhan
bobot puluhan GB (Kev) atau akun dan kunci (Jev), jadi tidak ada Brier,
NLL, atau ECE dari mereka di `runs/`.

## Yang belum dicoba

- **setepah**: tidak ditemukan sebagai alat yang bisa dipasang. Bila itu
  nama lain untuk salah satu di atas, atau alat lain, sebutkan alamatnya.
- Ollama sendiri tidak dipasang. Ollama adalah server, bukan klien; yang
  diuji adalah bentuk API-nya (`/api/chat`, `/api/generate`, `/api/tags`,
  `HEAD /`, `/api/version`, `/api/show`) lewat tes HTTP, bukan dengan biner
  Ollama. Tiga rute terakhir ditambahkan agar `ollama list`, `ollama show`,
  dan `ollama run` tidak gagal karena rute yang hilang.
- Tidak ada uji dengan kunci API, TLS, atau banyak koneksi sekaligus.

## Usul kerja sama

Ketiga alat punya jalur "provider OpenAI-compatible". Jeumpa bisa menjadi
provider keputusan di sana: satu baris fitur masuk, satu kelas keluar,
tanpa LLM. Bila ingin mengajukan ini ke proyek mereka, kirim tautan
`docs/deploy.md` dan `docs/integrations.md` beserta satu contoh `curl`.
Belum ada issue atau surel yang dikirim; itu menunggu persetujuan.
