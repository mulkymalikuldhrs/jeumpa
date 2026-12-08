# ADR-0005 — Probability-first sebagai arah utama Jeumpa

- Status: diterima
- Tanggal: 2026-12-03
- Prinsip: #1, #2, #3, #4, #5, #6, #7, #8

## Konteks

Jeumpa perlu menghasilkan estimasi probabilitas yang dapat dievaluasi,
dikalibrasi, direplay, dan digunakan oleh software lain. Repository
sudah menetapkan batas model inti ≤40 juta parameter, runtime Rust,
training Python di `train/`, ONNX sebagai kontrak, jalur offline, serta
abstain dan conformal sebagai bagian dari desain.

Roadmap sebelumnya menempatkan Transformer dan kuantisasi sebelum
probabilistic baseline. Itu menambah kompleksitas sebelum kualitas
probabilitas dasar dapat dibuktikan. Repository tidak memuat implementasi
attention maupun modul/crate Bahasa Aceh; yang ada hanya rencana modul
offline yang belum diimplementasikan (`docs/architecture.md`). Asumsi lama
bahwa komponen itu sudah ada tidak mengubah prioritas produk.

> **Koreksi (2026-12-06).** Draf awal bagian ini menyatakan repository
> memiliki implementasi attention dan modul Bahasa Aceh. Itu keliru secara
> faktual dan dicatat di sini, bukan dihapus, agar jejak ADR tetap utuh.
> Koreksi ini tidak mengubah keputusan probability-first.

## Keputusan

Jeumpa menggunakan **probability-first development strategy**.
Prioritas utama adalah probabilistic baseline yang transparan, metrik
probabilitas, calibration, uncertainty, conformal prediction, dan
abstention. Semua itu dibangun dan dievaluasi sebelum model hierarkis,
NCM, Transformer generatif, atau predictor domain pasar menjadi bagian
inti.

Batas ≤40 juta berlaku untuk jumlah seluruh parameter neural yang
dimuat bersama dalam satu konfigurasi inference (encoder, predictor,
dan learned heads). Empat puluh juta adalah plafon, bukan target ukuran.
Model awal harus sekecil yang mampu menyelesaikan tugas dengan hasil
terukur.

Alur keputusan:

```
input → codec/feature encoder → probabilistic predictor
      → calibration → conformal + uncertainty
      → decision head → abstain/risk policy → structured output
```

Rust tetap digunakan untuk core, inference, dan serving. Python hanya
digunakan di `train/` untuk training dan evaluasi. ONNX menjadi format
pertukaran model. Model tidak mengubah bobot diam-diam saat inference
atau produksi; promosi model dilakukan offline setelah evaluasi,
versioning, dan rollback tersedia.

## Alternatif yang ditolak

- Chatbot/LLM sebagai inti — tidak sesuai dengan produk berupa distribusi
  probabilitas dan keputusan terstruktur.
- Transformer-first — kompleksitas sebelum baseline probabilitas terbukti.
- Menghabiskan plafon 40M — jumlah parameter bukan sasaran kualitas.
- Self-training dari output model yang belum diverifikasi — berisiko
  memperkuat kesalahan dan menyebabkan model collapse.
- Menganggap confidence sebagai probabilitas terkalibrasi — istilah dan
  maknanya berbeda.
- Menggabungkan predictor, calibrator, decision policy, dan risk gate
  menjadi satu komponen opaque — sulit diuji dan diaudit.

## Konsekuensi

Baik:
- Kualitas probabilitas dapat diukur sejak tahap awal.
- Baseline kecil menjadi pembanding wajib bagi model kompleks.
- Kalibrasi dan abstain menjadi fitur yang diuji, bukan klaim.
- Runtime tetap offline dan tidak memerlukan LLM.

Buruk:
- Jeumpa tidak menjadi chatbot generatif pada v1.
- Diperlukan label, definisi target, dan protokol split yang disiplin.
- Kalibrasi pada satu domain tidak otomatis berlaku pada domain lain.
- Conformal coverage memiliki asumsi; jaminan split-conformal standar
  bergantung pada exchangeability dan tidak boleh digeneralisasi begitu
  saja ke time-series non-stasioner.

Yang harus diselaraskan:
- `README.md`, terjemahan README, `AGENTS.md`, dan `TODO.md`.
- `docs/architecture.md`, `docs/design.md`, `docs/blueprint.md`.
- `docs/criteria.md`, `docs/data.md`, `docs/testing.md`.
- `docs/api.md`, `docs/model-card.md`, `docs/glossary.md`.
- `schemas/decision.schema.json` dan `CHANGELOG.md`.

## Cara memverifikasi

1. Total parameter neural pada satu konfigurasi inference ≤40M.
2. Brier Score, NLL, accuracy, dan ECE dilaporkan bersama baseline.
3. ECE target <0,15 pada split evaluasi yang ditetapkan; definisi binning
   dan jumlah sampel dilaporkan.
4. Probability-calibration dan conformal-calibration tidak dipakai
   untuk training bobot atau final-test tuning.
5. Prediction-set coverage dan average set size dilaporkan pada test,
   dengan nominal coverage dan asumsi metode dicatat.
6. Abstention rate, selective risk, dan alasan abstain dilaporkan; tidak
   dipaksakan ke rentang persentase tertentu.
7. Replay untuk input, model, dan konfigurasi yang sama sesuai kontrak.
8. Python/ONNX/Rust parity diuji.
9. Latency dan RAM hanya dinyatakan lulus setelah bukti tersimpan di
   `runs/<session>/metrics.json`.

Tinjau ADR ini setelah Gate 2 dan Gate 3. Model kompleks hanya diterima
jika mengungguli baseline atau memberi trade-off terukur yang memang
dibutuhkan.
