<p align="center">
  <img src="../../assets/banner.svg" alt="Jeumpa — predictive · concept · decision" width="100%">
</p>

<h1 align="center">Jeumpa</h1>

<p align="center"><b>Mesin keputusan ubeut. Jalan bak CPU. Offline. Hana server, hana akun.</b></p>

<p align="center">
  <a href="../../README.md">English</a> ·
  <a href="README.id.md">Indonesia</a> ·
  <a href="README.ace.md">Aceh</a> ·
  <a href="README.zh.md">中文</a> ·
  <a href="README.ru.md">Русский</a> ·
  <a href="README.ja.md">日本語</a>
</p>

---

## Peue nyoe

Jeumpa teurimong saboh keadaan — teks, angka pasar, gambar — lalu geupeuwoe sesuatu nyang jeuet geungui lansông lé kode laén: pilihan, skor, atawa probabilitas, ngon tingkat keyakinan. Nyoe kon chatbot. Hana geutuléh paragraf.

Meunyo input di luwa peungetahuan model, Jeumpa geujawoeb **"hana lôn teupeue"**. Nyan jawoeb nyang sah, kon kegagalan.

## Batas keras

| Batas | Nilai | Keadaan |
|---|---|---|
| Model inti | ≤ 40 juta parameter | geujaga lé tes sejak Fase 1 |
| Jalur ceupat tanpa LLM | < 500 ms bak CPU 8 GB | target |
| Kalibrasi | ECE < 0,15 | target |
| RAM puncak | < 1,5 GB | target |
| Jaringan bak `jeumpa-core` | hana | geujaga |
| `unsafe` | hana bak v1 | geujaga |

## Keadaan

Fase 0 (fondasi) ka lulus gate. Ók nyang laén masih rencana.

Ka geuukô, dari `runs/000-baseline/metrics.json`: tugaih XOR, 2000 epoch, laju belajar 0,5, seed 42, 17 parameter, loss akhé `4,83e-13`, galat absolut paléng rayeuk `8,34e-7`.

Hana lom geuukô: latensi, RAM, ECE, hasil model basa. Bek neucitat angka nyang hana bak `runs/`.

## Puphôn

```bash
cargo test                                      # tes numerik tensor ngon operasi
cargo run -p jeumpa-core --example xor_baseline  # geucetak metrik dalam JSON
./scripts/verify.sh                             # fmt + clippy + test
```

Perlu Rust stable. Hana nyang meusambông u jaringan.

## Peta jalan

Saboh fase, saboh gate. Gate lulus meunyo limong nyoe na: tes ijo, angka bak `runs/<sesi>/metrics.json`, `USABLE.md` ka geutuléh, hasil geupeugah u po proyek, dan angka geupeutamah bak pesan commit.

| Fase | Isi | Gate |
|---|---|---|
| 0 · Fondasi | tensor, ops, Linear/MLP, XOR, kerangka runner | **lulus** |
| 1 · Transformer | attention, multi-head, RoPE, model basa aksara, `replay.rs` | teuhah |
| 2 · Kuantisasi | dequantisasi Q4_0, kernel ternary, banding lhéë format | teuhah |
| 3 · Mesin keputusan | head choice · score · noul, kalibrasi suhu, conformal, abstain, router aksara, pemuat ONNX | teuhah |
| 4 · NCM | tokenizer residual VQ, generator block-diagonal, sampler 12 langkah, inference Rust | teuhah |
| 5 · Hierarkis | head mubaca kode lapisan tengah, berhenti awai lé conformal | teuhah |
| 6 · Pasar | port Kronos-small, backtester, tes anti-kebocoran, risk gate | teuhah |
| 7 · Serve | API axum kompatibel OpenAI, ekspor ONNX, WASM | teuhah |
| 8 · Agen | loop perkakas bak sandbox, diff review, audit log | teuhah |

Rincian: [`TODO.md`](../../TODO.md). Syarat gate: [`docs/criteria.md`](../criteria.md).

## Struktur repo

```
crates/jeumpa-core/      tensor · operasi · kuantisasi · determinisme
crates/jeumpa-decide/    head keputusan · kalibrasi · conformal · router
crates/jeumpa-ncm/       tokenizer + generator (inference)
crates/jeumpa-market/    Kronos · backtester · risk gate
crates/jeumpa-serve/     API kompatibel OpenAI · CLI · WASM
train/                   Python HANYA di sinoe (ADR-0002)
docs/                    arsitektur · design · criteria · ADR · i18n
configs/ schemas/        konfigurasi model ngon dataset · skema JSON
runs/                    saboh direktori saboh percobaan, isi jih angka
assets/ scripts/         ilustrasi · bench.sh · verify.sh · sync-remotes.sh
```

## Aturan

- Rust keu inti. Python hanya bak `train/`. Kontrak geudua nyan: ONNX.
- Hana angka tanpa bukti bak `runs/`.
- Hana jaringan, hana server, hana akun bak jalur inti.
- Hana pèng haba, hana eksekusi otomatis.

Aturan peunoh: [`AGENTS.md`](../../AGENTS.md). Alur kontribusi: [`CONTRIBUTING.md`](../../CONTRIBUTING.md).

## Lisensi ngon kredit

Apache-2.0 — kalon [`LICENSE`](../../LICENSE).

Geupeugot lé **Mulky Malikul Dhaher**. Bungong Jeumpa, bunga identitas Aceh.

---

*Terjemahan nyoe geucok dari [`README.md`](../../README.md). Meunyo na bida, versi Inggris nyang geungui. Na salah narit? Peugah, lôn peuréksa.*
