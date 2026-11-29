<p align="center">
  <img src="../../assets/banner.svg" alt="Jeumpa — predictive · concept · decision" width="100%">
</p>

<h1 align="center">Jeumpa</h1>

<p align="center"><b>Mesin keputusan kecil. Jalan di CPU. Offline. Tanpa server, tanpa akun.</b></p>

<p align="center">
  <a href="../../README.md">English</a> ·
  <a href="README.id.md">Indonesia</a> ·
  <a href="README.ace.md">Aceh</a> ·
  <a href="README.zh.md">中文</a> ·
  <a href="README.ru.md">Русский</a> ·
  <a href="README.ja.md">日本語</a>
</p>

---

## Apa ini

Jeumpa menerima keadaan — teks, angka pasar, gambar — lalu mengembalikan sesuatu yang bisa langsung dipakai kode lain: pilihan, skor, atau probabilitas, beserta tingkat keyakinan. Ini bukan chatbot. Ini tidak menulis paragraf.

Kalau masukannya di luar yang pernah dilihat model, Jeumpa menjawab **"saya tidak tahu"**. Itu jawaban yang sah, bukan kegagalan.

## Batas keras

| Batas | Nilai | Status |
|---|---|---|
| Model inti | ≤ 40 juta parameter | dijaga tes sejak Fase 1 |
| Jalur cepat tanpa LLM | < 500 ms di CPU 8 GB | target |
| Kalibrasi | ECE < 0,15 | target |
| RAM puncak | < 1,5 GB | target |
| Jaringan di `jeumpa-core` | nol | dijaga |
| `unsafe` | tidak dipakai di v1 | dijaga |

## Status

Fase 0 (fondasi) lulus gate. Setelah itu semuanya masih rencana.

Sudah diukur, dari `runs/000-baseline/metrics.json`: tugas XOR, 2000 epoch, laju belajar 0,5, seed 42, 17 parameter, loss akhir `4,83e-13`, galat absolut maksimum `8,34e-7`.

Belum diukur: latensi, RAM, ECE, hasil model bahasa apa pun. Jangan kutip angka yang tidak ada di `runs/`.

## Mulai

```bash
cargo test                                      # tes numerik tensor dan operasi
cargo run -p jeumpa-core --example xor_baseline  # mencetak metrik sebagai JSON
./scripts/verify.sh                             # fmt + clippy + test
```

Butuh Rust stable. Tidak ada yang menyentuh jaringan.

## Peta jalan

Satu fase, satu gate. Gate lulus hanya kalau kelimanya ada: tes hijau, angka di `runs/<sesi>/metrics.json`, `USABLE.md` ditulis, hasilnya dijelaskan ke pemilik, dan angkanya masuk pesan commit.

| Fase | Isi | Gate |
|---|---|---|
| 0 · Fondasi | tensor, ops, Linear/MLP, XOR, kerangka runner | **lulus** |
| 1 · Transformer | attention, multi-head, RoPE, model bahasa karakter, `replay.rs` | terbuka |
| 2 · Kuantisasi | dequantisasi Q4_0, kernel ternary, banding tiga format | terbuka |
| 3 · Mesin keputusan | head choice · score · noul, kalibrasi suhu, conformal, abstain, router aksara, pemuat ONNX | terbuka |
| 4 · NCM | tokenizer residual VQ, generator block-diagonal, sampler 12 langkah, inference Rust | terbuka |
| 5 · Hierarkis | head membaca kode lapisan tengah, berhenti awal lewat conformal | terbuka |
| 6 · Pasar | port Kronos-small, backtester, tes anti-kebocoran, risk gate | terbuka |
| 7 · Serve | API axum kompatibel OpenAI, ekspor ONNX, WASM | terbuka |
| 8 · Agen | loop perkakas di sandbox, diff review, audit log | terbuka |

Rincian per butir: [`TODO.md`](../../TODO.md). Syarat gate: [`docs/criteria.md`](../criteria.md).

## Struktur repo

```
crates/jeumpa-core/      tensor · operasi · kuantisasi · determinisme
crates/jeumpa-decide/    head keputusan · kalibrasi · conformal · router
crates/jeumpa-ncm/       tokenizer + generator (inference)
crates/jeumpa-market/    Kronos · backtester · risk gate
crates/jeumpa-serve/     API kompatibel OpenAI · CLI · WASM
train/                   Python HANYA di sini (ADR-0002)
docs/                    arsitektur · design · criteria · ADR · i18n
configs/ schemas/        konfigurasi model dan dataset · skema JSON
runs/                    satu direktori per percobaan, isinya angka
assets/ scripts/         ilustrasi · bench.sh · verify.sh · sync-remotes.sh
```

## Aturan

- Rust untuk inti. Python hanya di `train/`. Kontrak keduanya: ONNX.
- Tanpa angka tanpa bukti di `runs/`.
- Tanpa jaringan, tanpa server, tanpa akun di jalur inti.
- Tanpa uang nyata, tanpa eksekusi otomatis.

Aturan lengkap: [`AGENTS.md`](../../AGENTS.md). Alur kontribusi: [`CONTRIBUTING.md`](../../CONTRIBUTING.md).

## Lisensi dan kredit

Apache-2.0 — lihat [`LICENSE`](../../LICENSE).

Dibuat oleh **Mulky Malikul Dhaher**. Bungong Jeumpa, bunga identitas Aceh.

---

*Berkas ini mengikuti [`README.md`](../../README.md). Kalau keduanya berbeda, versi Inggris yang berlaku.*
