<p align="center">
  <img src="../../assets/banner.svg" alt="Jeumpa — predictive · concept · decision" width="100%">
</p>

<h1 align="center">Jeumpa</h1>
<p align="center"><b>Mesin kecerdasan probabilistik kecil. Probability-first. CPU-first. Offline-first.</b></p>

<p align="center">
  <a href="../../README.md">English</a> ·
  <a href="README.id.md">Indonesia</a> ·
  <a href="README.ace.md">Aceh</a> ·
  <a href="README.zh.md">中文</a> ·
  <a href="README.ru.md">Русский</a> ·
  <a href="README.ja.md">日本語</a>
</p>

---

## Apa itu Jeumpa?

Jeumpa adalah mesin prediksi probabilistik dan pengambilan keputusan terstruktur. Ia menerima observasi terstruktur lalu menghasilkan distribusi probabilitas, estimasi ketidakpastian, prediction set, dan keputusan yang dapat dibaca mesin.

Jeumpa **bukan chatbot**. LLM dan generasi bahasa bukan inti produk atau prasyarat jalur keputusan v1. Prioritasnya adalah probabilitas yang dapat diukur, dikalibrasi, direproduksi, dan diuji.

Jika bukti tidak cukup atau input berada di luar distribusi yang didukung, Jeumpa boleh melakukan **abstain**: tidak memberikan keputusan.

## Arah utama

**Probability-first. Maksimal 40 juta parameter.**

40 juta adalah batas keras gabungan seluruh parameter neural yang aktif bersama dalam satu konfigurasi inference, bukan target ukuran dan bukan kuota terpisah per komponen. Model awal harus sekecil mungkin selama mampu menyelesaikan tugas dengan hasil terukur.

Urutan pembangunan:
1. Fondasi numerik dan baseline prediktor transparan.
2. Evaluasi probabilitas, calibration, uncertainty, conformal prediction, dan abstain.
3. Inference Rust serta parity Python → ONNX → Rust.
4. NCM/hierarchical predictor hanya jika unggul pada data held-out.
5. Ekstensi domain seperti time-series dan market forecasting.
6. Serving dan agent tooling setelah core stabil.

Attention dan model hierarkis tetap menjadi opsi riset; keduanya bukan prasyarat mesin probabilitas.

## Batas dan status

| Batas | Nilai | Status |
|---|---:|---|
| Total parameter neural yang aktif bersama | ≤40M | batas desain |
| Jalur inference cepat | <500 ms pada CPU 8 GB | target, belum diukur |
| Calibration ECE | <0,15 | terukur 0,101 (sintetis) dan 0,018 (WDBC) pada test, 15 bin |
| Peak RAM | <1,5 GB | target, belum diukur |
| Network di `jeumpa-core` | nol | aturan arsitektur |
| `unsafe` pada v1 | tidak digunakan | aturan proyek |

**Fase 0 — fondasi numerik telah lulus.** Bukti XOR tersedia di
`runs/000-baseline/metrics.json`: 2.000 epoch, learning rate 0,5,
seed 42, 17 parameter, 4/4 benar. Error akhir tepat nol pada presisi
`f32` karena tanh menjenuh; itu artefak tugas empat titik, bukan klaim
akurasi umum.

**Fase 1 — probability baseline lulus pada tugas sintetis.** Prior,
logistic regression, dan MLP kecil dibandingkan di
`runs/001-probability-baseline/metrics.json`: accuracy test 0,275 / 0,675
/ 0,625, NLL 1,1032 / 0,7272 / 0,8577. Model terpilih adalah logistic
regression, bukan MLP.

Temperature scaling (T = 1,183) menurunkan NLL test 0,7272 → 0,7173 dan
Brier 0,4362 → 0,4315, tetapi ECE naik 0,0979 → 0,1009. Split-conformal
pada nominal 0,90 menghasilkan coverage 0,9083 dengan rata-rata set 1,80.

**Fase 1 juga diulang pada data nyata.** WDBC (UCI ID 17, CC BY 4.0, 569
sampel, 30 fitur) memberi accuracy test 0,982 untuk logistic regression
dan 0,965 untuk MLP; NLL 0,0484 lawan 0,0930. Model terpilih tetap
logistic. Temperature T = 0,399 justru mempertajam probabilitas dan
menurunkan NLL ke 0,0291 serta ECE dari 0,0393 ke 0,0184, tetapi
conformal menghasilkan 6 set kosong dari 57 sampel test; policy abstain
sekarang memperlakukan set kosong sebagai abstain, jadi 6 dari 57 sampel
abstain dan selective risk pada 51 yang dijawab adalah 0. Rincian:
`runs/002-wdbc-baseline/REPORT.md`.

Reliability bins kini tersimpan di `metrics.json`. Baseline OOD/unbound
memakai ambang pada target false-positive 0,05: pada test WDBC detektor
confidence menandai 6 dari 57 sampel (FPR 0,105) dan detektor jarak fitur
4 dari 57 (0,070). Set OOD kini data nyata: **WDBC Prognostic** (UCI ID
16, CC BY 4.0), 30 fitur inti sel yang sama dengan pasien dan endpoint
berbeda. Karena 156 dari 198 barisnya mengulang vektor fitur WDBC, baris
itu dibuang saat evaluasi dan tersisa 42 kasus; confidence mendeteksi
2/42 (FNR 0,952) dan jarak fitur 6/42 (FNR 0,857). Pada pergeseran nyata,
kedua detektor hampir buta.

Decision head, parity ONNX/Rust, latency, dan peak RAM belum memiliki
hasil yang boleh diklaim. Snapshot ini juga tidak memuat
implementasi attention maupun crate `jeumpa-aceh`; dokumentasi lama
menyebutnya ada, dan itu keliru.

## Alur arsitektur

```
input terstruktur
    ↓
codec / feature encoder
    ↓
probabilistic predictor
    ↓
calibration
    ↓
uncertainty + conformal prediction
    ↓
decision head + abstain policy
    ↓
output terstruktur
```

Predictor mengestimasi hasil. Calibration menguji reliabilitas
probabilitas. Conformal membentuk prediction set berdasarkan asumsi
metode. Decision head menerapkan aturan keputusan. Risk gate membatasi
tindakan lanjutan.

## Roadmap

| Fase | Isi | Status |
|---|---|---|
| 0 · Fondasi | tensor, ops, Linear/MLP, XOR | **lulus** |
| 1 · Probability baseline | distribusi binary/multiclass, logistic regression, MLP kecil, Brier/NLL | **lulus (sintetis + data nyata WDBC)** |
| 2 · Calibration & uncertainty | temperature scaling, ECE, reliability, conformal, abstain, OOD | **lulus dengan batas**: semua terukur; OOD pada kohort eksternal nyata, tetapi kedua detektor masih lemah (FNR 0,952/0,857) |
| 3 · Rust inference | ONNX, parity, replay, latency/RAM | **sebagian**: kontrak, ekspor, dan parity terukur; replay, latency/RAM, uji offline belum |
| 4 · Hierarchical/NCM | model bertingkat hanya jika terbukti bermanfaat | riset opsional |
| 5 · Domain extension | time-series/market, backtest, anti-leakage, risk gate | rencana |
| 6 · Serving | structured API dan CLI; WASM belakangan | rencana |
| 7 · Agent tools | sandbox, diff review, audit log | ditunda |

Daftar tugas: [`TODO.md`](../../TODO.md). Syarat gate:
[`docs/criteria.md`](../criteria.md). Keputusan: [`docs/adr/`](../adr/).

## Aturan teknis

- Rust untuk core, inference, dan serving.
- Python hanya di `train/`; ONNX menjadi kontrak ekspor.
- Jalur keputusan v1 tidak membutuhkan LLM atau jaringan.
- Training dan promosi model dilakukan offline; tidak ada perubahan bobot diam-diam.
- Train, validation, probability-calibration, conformal-calibration,
  dan final test wajib dipisah.
- Prediksi bukan perintah transaksi. Tidak ada eksekusi uang nyata otomatis.

Dokumen utama dan versi paling lengkap: [`README.md`](../../README.md).
Lisensi Apache-2.0.
