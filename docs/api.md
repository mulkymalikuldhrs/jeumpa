# API

Dua muka, satu mesin.

## Jalur utama — `/v1/decide`

Ini jalur yang sesungguhnya, dan ia tidak pernah memanggil LLM.

```json
POST /v1/decide
{
  "state": { "text": "..." },
  "questions": {
    "arah": {
      "type": "choice",
      "instructions": "Arah posisi?",
      "criteria": { "long": "...", "short": "...", "wait": "..." }
    },
    "kekuatan": {
      "type": "score",
      "instructions": "Seberapa kuat?",
      "criteria": ["lemah", "cukup", "kuat", "sangat kuat"]
    },
    "breakout": {
      "type": "noul",
      "instructions": "Apakah ini breakout?"
    }
  }
}
```

Jawabannya:

```json
{
  "answers": {
    "arah":     { "choice": "wait", "confidence": 0.60,
                  "probs": {"long":0.12,"short":0.28,"wait":0.60} },
    "kekuatan": { "score": 1.4, "confidence": 0.55 },
    "breakout": { "noul": 0.31 }
  },
  "conformal": { "set": ["wait"], "coverage": 0.90 },
  "abstain": false,
  "unbound": false,
  "levels_used": 6,
  "ms": 214,
  "model": "jeumpa-ncm-40m@sha256:...",
  "why": "Tidak ada konfirmasi entry yang cukup."
}
```

`why` selalu satu baris. Penjelasan panjang ada di `/v1/explain`, dan itu
memanggil LLM — sengaja dipisah dari jalur keputusan.

## Jalur kompatibel — `/v1/chat/completions`

Supaya alat yang sudah ada bisa memakai Jeumpa tanpa diubah. Permintaan
diterjemahkan ke `/v1/decide` bila isinya pertanyaan terstruktur; kalau
tidak, ditolak dengan 422 dan pesan yang jelas.

## Lain-lain

| Endpoint | Guna |
|---|---|
| `GET /v1/models` | daftar model beserta hash |
| `GET /health` | siap, versi, pemakaian RAM |
| `POST /v1/forecast` | Kronos: OHLCV menjadi distribusi |
| `POST /v1/explain` | satu-satunya endpoint yang memanggil LLM |

## Aturan

- Keluaran selalu JSON yang tervalidasi skema. Tidak ada teks bebas.
- Setiap jawaban memuat `model` dan `ms`.
- `/v1/decide` tidak boleh membuka koneksi jaringan keluar.
