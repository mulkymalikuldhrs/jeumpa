# Arsitektur Jeumpa

## Tujuan

Jeumpa adalah mesin prediksi probabilistik dan keputusan terstruktur.
Jalur inti tidak memerlukan chatbot, LLM, jaringan, atau server eksternal.

## Lapisan keputusan

```
Input
  ↓
Router / Input validation
  ↓
Codec / Feature encoder
  ↓
Predictor → raw probability distribution
  ↓
Calibration
  ↓
Uncertainty + Conformal prediction
  ↓
Decision head
  ↓
Abstain policy / optional domain risk gate
  ↓
Structured output + audit metadata
```

### Tanggung jawab

| Lapisan | Tanggung jawab | Bukan tanggung jawabnya |
|---|---|---|
| Input/router | validasi bentuk, tipe, domain, dan versi skema | membuat prediksi |
| Codec | mengubah input menjadi representasi numerik | memilih keputusan |
| Predictor | menghasilkan logits/distribusi atau parameter distribusi | mengklaim probabilitas terkalibrasi |
| Calibration | memperbaiki reliabilitas probabilitas pada data kalibrasi | memperbaiki ranking/akurasi secara ajaib |
| Conformal | membentuk prediction set pada asumsi yang dinyatakan | memberi probabilitas posterior per kelas |
| Decision head | menerapkan pertanyaan, utility, dan aturan keputusan | mengubah skor menjadi klaim kepastian |
| Abstain/OOD | menolak saat bukti tidak cukup atau input di luar domain | menyembunyikan error |
| Risk gate | menolak tindakan downstream yang melampaui batas | mengeksekusi transaksi otomatis |

## Kontrak konseptual

Kontrak trait berikut adalah rencana, bukan modul yang sudah ada.
`jeumpa-core`, `jeumpa-decide`, `jeumpa-onnx`, dan `jeumpa-ncm` sudah
terisi; `jeumpa-market` baru berisi fondasi Fase 5 (parser bar OHLCV,
split kronologis, uji anti-lookahead), `jeumpa-serve` berisi CLI dan API
structured inference (Gate 6 lulus dengan batas), dan `jeumpa-agent`
berisi kerangka Gate 7.

```rust
trait Codec {
    fn encode(&self, input: &Input) -> Codes;
    fn decode(&self, codes: &Codes) -> Output;
}

trait Predictor {
    fn step(&mut self, ctx: &Codes, level: usize) -> Dist;
}

trait Decider {
    fn decide(&self, features: &[f32], q: &Question) -> Decision;
}
```

`Dist` harus memiliki semantik eksplisit: untuk klasifikasi, probabilitas
kelas non-negatif yang jumlahnya 1; untuk regresi/time-series, parameter
distribusi atau quantile yang terdokumentasi. Jangan menyebut logits,
softmax score, confidence, dan calibrated probability sebagai hal yang
sama.

Calibration, conformal, dan abstention akan menjadi komponen terpisah
di `jeumpa-decide`. Bentuk trait final ditentukan saat implementasi,
dengan tes kontrak; jangan mengklaim modul tersebut sudah ada.

## Pembagian crate

- `jeumpa-core`: tensor, operasi numerik, determinisme, batas parameter.
- `jeumpa-decide`: distribusi, metrik, calibration, conformal, abstain,
  OOD, decision head.
- `jeumpa-onnx`: pembaca dan eksekutor ONNX terbatas tanpa dependensi
  (ADR-0004); bukan runtime ONNX umum.
- `jeumpa-ncm`: codec/predictor hierarkis opsional. Tahap A selesai:
  tokenizer residual-VQ deterministik (encode/decode/quantize, penolakan
  input non-finite), dikunci oleh fixture golden di
  `crates/jeumpa-ncm/data/golden-tokenizer.txt` dan dibuktikan sama di
  proses terpisah lewat bin `ncm_codes`. Tahap B sudah dijalankan dan
  **dihentikan**: predictor coarse-to-fine dengan early exit ada di
  `jeumpa-ncm::predictor` dan diukur pada 10 seed sintetis + WDBC di
  `runs/004-ncm-baseline/` (run pertama di `runs/009-ncm-baseline/`);
  hasilnya negatif terhadap baseline Gate 1, jadi Gate 4 tetap terbuka dan
  tidak ada lanjutan model yang lebih besar dari data ini.
- `jeumpa-market`: split kronologis, anti-lookahead, helper backtest
  Fase 5 (biaya fee/spread/slippage, latency, sinyal arah), dan risk gate
  murni (`risk`, tanpa I/O, belum dihubungkan ke backtest) sudah ada;
  adapter time-series lain belum.
- `jeumpa-serve`: CLI dan API structured inference.
- `jeumpa-agent`: kerangka Gate 7 — sandbox satu akar, unified diff,
  review manusia, audit log berantai hash, dan loop pemilih tindakan
  berbasis aturan (ADR-0009). Tidak dipakai `jeumpa-serve` dan tidak
  menyentuh jalur keputusan.

`jeumpa-serve` berisi CLI dan API structured inference (Gate 6 lulus dengan
batas); `jeumpa-market` berisi fondasi split, baseline Fase 5, helper
backtest berbiaya, dan risk gate murni yang belum dihubungkan ke eksekusi. Pembanding eksternal Laya dan Kronos berjalan di `train/`, bukan
sebagai crate, dan tidak pernah menjadi dependensi jalur keputusan
(ADR-0006). Tidak ada crate `jeumpa-aceh` pada snapshot ini; rencana modul
Bahasa Aceh offline belum diimplementasikan.

Tidak ada crate yang bergantung pada `serve`. `jeumpa-core` tidak
melakukan I/O jaringan.

## Training dan inference

- Training/evaluasi/calibration fitting: Python di `train/`.
- Artefak pertukaran: ONNX dan metadata yang dipin/hash; kontraknya di
  `docs/model-artifact.md` dan `schemas/model-bundle.schema.json`.
- Inference: Rust.
- Promosi: offline, evaluasi held-out, versioning, dan rollback.
- Produksi tidak mengubah bobot model inti secara online.

## Data dan determinisme

Setiap keputusan mencatat model hash, config hash, versi skema, dan
input/reference hash sesuai kebijakan privasi. Jangan menyimpan data
pribadi mentah tanpa kebutuhan dan izin. Replay harus menggunakan
artefak dan konfigurasi yang sama.

## Batas parameter

Batas 40M menghitung seluruh parameter neural yang dimuat dalam satu
konfigurasi inference: encoder + predictor + learned heads. Hitung semua
parameter yang resident/loaded dalam konfigurasi tersebut, termasuk modul
bertahap atau conditional yang tidak dieksekusi pada jalur request tertentu.
Early-exit, routing, atau conditional execution tidak boleh dipakai untuk
menghitung hanya subset parameter yang kebetulan aktif pada satu request.
Jangan menghitung tiap komponen sendiri-sendiri. Kuantisasi mengubah
representasi bobot, bukan jumlah parameternya.

## Conformal dan time-series

Split-conformal standar memerlukan asumsi exchangeability untuk jaminan
coverage marginal. Data time-series biasanya memiliki dependensi waktu
dan distribution shift; jangan menjanjikan coverage nominal tanpa
metode dan validasi yang sesuai. Laporkan coverage aktual pada test,
horizon, regime, dan ukuran prediction set.

## Determinisme

Replay mencatat model hash, config hash, versi runtime, dan input.
Toleransi numerik antar perangkat boleh didefinisikan eksplisit; klaim
"identik persis" hanya berlaku pada konfigurasi determinisme yang memang
menjamin hal itu.
