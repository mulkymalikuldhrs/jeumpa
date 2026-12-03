# Jeumpa — Probability-first

Jeumpa nyo mesin prediksi probabilitas ngon keputusan nyang terstruktur.
Jeumpa geuteurimong input nyang teuratur, geupeuwoe distribusi
probabilitas, ukuran ketidakpastian, prediction set, ngon keputusan
nyang jeuet geubaca lé kode.

Jeumpa **kon chatbot**. LLM kon inti produk dan kon syarat keu jalur
keputusan versi pertama.

## Arah utama

**Probability-first. Batas maksimal 40 juta parameter.**

40 juta nyan batas gabungan parameter neural nyang aktif meusajan
dalam saboh konfigurasi inference, kon target ukuran model. Model
pertama harus ubeut dan sederhana, asal hasil jih jeuet geuukur.

Urutan pembangunan:
1. Fondasi numerik dan baseline predictor.
2. Brier Score, NLL, calibration, uncertainty, conformal, abstain.
3. Inference Rust dan kontrak ONNX.
4. NCM/hierarchical hanya meunyoe hasil uji held-out leubeh get.
5. Ekstensi time-series/pasar.
6. Serving dan agent tools setelah core stabil.

Implementasi attention dan modul Bahasa Aceh nyang ka na tetap
geupeugah. Nyan kon berarti probability baseline ka lulus.

## Batas

| Batas | Nilai | Keadaan |
|---|---:|---|
| Parameter neural gabungan | ≤40M | batas keras |
| Inference CPU 8 GB | <500 ms | target, goh geuukô |
| ECE | <0,15 | target, goh geuukô |
| RAM puncak | <1,5 GB | target, goh geuukô |
| Jaringan bak `jeumpa-core` | hana | aturan |

Fase 0 fondasi numerik ka lulus. Bukti XOR na bak
`runs/000-baseline/metrics.json`. Brier, NLL, ECE, conformal coverage,
latency, ngon RAM goh na hasil nyang jeuet geuklaim.

## Roadmap

| Fase | Isi | Keadaan |
|---|---|---|
| 0 · Fondasi | tensor, ops, MLP, XOR | **lulus** |
| 1 · Probability baseline | distribusi, logistic regression, MLP kecil, Brier/NLL | rencana |
| 2 · Calibration | ECE, reliability, conformal, abstain, OOD | rencana |
| 3 · Rust inference | ONNX, parity, replay, latency/RAM | rencana |
| 4 · NCM | hierarchical predictor, riset opsional | opsional |
| 5 · Time-series/pasar | distribusi, backtest, anti-leakage | rencana |
| 6 · Serving | API terstruktur dan CLI | rencana |
| 7 · Agent | sandbox dan audit log | teuhah |

Dokumen utama: [README](../../README.md). Daftar tugas:
[`TODO.md`](../../TODO.md). Syarat gate:
[`docs/criteria.md`](../criteria.md).
