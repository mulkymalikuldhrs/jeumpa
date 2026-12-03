# API — structured probabilistic inference

Kontrak ini mendeskripsikan target API. Endpoint belum dianggap
terimplementasi sampai Gate serving lulus.

## Jalur utama — `POST /v1/decide`

Tidak memanggil LLM dan tidak membuka koneksi keluar. Input harus
terstruktur dan memiliki definisi target/pertanyaan yang jelas.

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

Abstain dapat dipicu oleh prediction set yang terlalu lebar, OOD/unbound,
input tidak valid, atau policy yang menolak risiko. Response tetap
mengembalikan probabilitas bila valid, tetapi `decision.choice` dapat
bernilai null dan `abstain=true`.

## Endpoint lanjutan

| Endpoint | Tujuan | Status |
|---|---|---|
| `GET /v1/models` | daftar model dan hash | rencana |
| `GET /health` | readiness dan pemakaian resource | rencana |
| `POST /v1/forecast` | distribusi time-series | rencana |
| `POST /v1/chat/completions` | adapter terbatas untuk request terstruktur saja | opsional |
| `POST /v1/explain` | penjelasan bahasa natural melalui sistem terpisah | bukan jalur inti/v1 |

## Aturan

- JSON tervalidasi dengan `schemas/decision.schema.json`.
- Setiap output menyertakan model/config/schema version dan latency.
- Tidak ada LLM pada jalur decide.
- Tidak ada network egress dari jalur core.
- Jangan menganggap probabilitas sebagai jaminan hasil individual.
