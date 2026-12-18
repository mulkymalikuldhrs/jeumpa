# API — structured probabilistic inference

Kontrak ini mendeskripsikan target API. Gate 6 sudah lulus dengan batas
(lihat `docs/criteria.md`): bagian response sudah dihasilkan hari ini,
sedangkan envelope request `state`/`question` belum diimplementasikan.

Bentuk **response** di bawah sudah dihasilkan hari ini oleh perintah CLI
`jeumpa-serve decide --bundle <dir> --json '<baris>'`, oleh `POST /decision`,
dan oleh `POST /v1/decide` di `jeumpa-serve`, dan keluaran itu diperiksa
terhadap `schemas/decision.schema.json` sebelum dicetak atau dikirim. Yang
belum ada adalah envelope request `state`/`question` seperti contoh di
bawah: ketiga jalur itu menerima satu baris fitur, dengan `threshold` dan
`no_abstain` opsional. `/v1/decide` adalah nama berversi untuk balasan yang
sama dengan `/decision`; ia belum membaca `state` atau `question`.

## Jalur utama — `POST /v1/decide`

Tidak memanggil LLM dan tidak membuka koneksi keluar. Input harus
terstruktur dan memiliki definisi target/pertanyaan yang jelas. **Hari ini**
rute ini menerima badan yang sama dengan `/decision` —
`{"features": [...]}` dengan `threshold` dan `no_abstain` opsional — dan
membalas objek keputusan yang sudah diperiksa skema. Envelope di bawah
adalah target, bukan bentuk yang diterima sekarang.

Contoh request:

```json
{
  "state": {
    "features": [0.12, 0.31, 0.08],
    "domain": "example"
  },
  "question": {
    "id": "outcome",
    "type": "choice",
    "classes": ["A", "B", "C"]
  },
  "policy": {
    "nominal_coverage": 0.9,
    "allow_abstain": true
  }
}
```

Contoh response (angka hanya ilustrasi, bukan benchmark Jeumpa):

```json
{
  "prediction": {
    "type": "multiclass",
    "classes": ["A", "B", "C"],
    "probabilities": [0.12, 0.73, 0.15],
    "selected": "B"
  },
  "uncertainty": {
    "calibrated": true,
    "calibration_method": "temperature_scaling",
    "prediction_set": ["B"],
    "nominal_coverage": 0.9,
    "unbound": false,
    "abstain": false
  },
  "decision": {
    "choice": "B",
    "reason_code": "policy_satisfied"
  },
  "metadata": {
    "model": "jeumpa-prob-baseline@sha256:...",
    "config_hash": "sha256:...",
    "schema_version": "1",
    "levels_used": 1,
    "ms": 12
  }
}
```

ECE, Brier, NLL, empirical coverage, dan reliability diagram adalah
metrik evaluasi dataset/run; jangan menyajikannya seolah-olah dapat
dihitung dari satu request.

## Tipe prediksi

- `binary`: probabilitas dua kelas dengan urutan kelas eksplisit.
- `multiclass`: distribusi atas kelas yang saling eksklusif.
- `regression_distribution`: parameter distribusi atau quantiles dengan
  unit dan horizon yang jelas.
- `time_series_distribution`: distribusi/quantiles per horizon.

Untuk klasifikasi, probabilitas harus finite, non-negative, dan jumlahnya
1 dalam toleransi numerik.

## Abstain

Abstain hanya berlaku setelah input lolos validasi dan predictor berhasil
menghasilkan distribusi yang valid. Untuk prediksi valid yang abstain,
response tetap membawa distribusi probabilitas, `uncertainty.abstain` wajib
`true`, dan `decision.choice` wajib `null`; konsumen tidak boleh
mengeksekusi pilihan dari response tersebut.

Input yang tidak valid adalah validation error, bukan abstention dan bukan
keputusan probabilistik. Kembalikan HTTP `400` dengan error envelope
terpisah (misalnya `error.code = "invalid_input"` dan detail field),
tanpa membuat-buat distribusi atau mengemasnya sebagai response
`JeumpaProbabilisticDecision`. Error envelope tersebut tidak divalidasi
menggunakan `schemas/decision.schema.json`.

## Endpoint lanjutan

| Endpoint | Tujuan | Status |
|---|---|---|
| `GET /v1/models` | daftar model | ada |
| `GET /health` | readiness (status dan nama model) | ada |
| `GET /api/version` | versi server untuk klien Ollama | ada |
| `POST /api/show` | detail model untuk klien Ollama | ada |
| `POST /v1/forecast` | distribusi time-series | rencana |
| `POST /v1/chat/completions` | adapter terbatas untuk request terstruktur saja | ada (terbatas, satu kelas) |
| `POST /v1/explain` | penjelasan bahasa natural melalui sistem terpisah | bukan jalur inti/v1 |

## Aturan

- Setiap successful decision response, termasuk abstention yang valid,
  harus tervalidasi dengan `schemas/decision.schema.json` dan menyertakan
  model/config/schema version serta latency.
- HTTP 400 validation-error envelope adalah respons error terpisah; jangan
  validasi dengan decision schema atau memaksakan metadata model yang tidak
  tersedia ketika predictor tidak dijalankan.
- Tidak ada LLM pada jalur decide.
- Tidak ada network egress dari jalur core.
- Jangan menganggap probabilitas sebagai jaminan hasil individual.
