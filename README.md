<p align="center">
  <img src="assets/banner.svg" alt="Jeumpa — predictive, concept, decision" width="100%">
</p>

<p align="center">
  <b>Mesin keputusan kecil: jalan di CPU, offline, tanpa server, tanpa akun.</b><br>
  Model inti tidak lebih dari 40 juta parameter. Boleh menjawab "saya tidak tahu".
</p>

---

## Apa ini

Jeumpa menerima keadaan — teks, angka pasar, gambar — lalu menjawab dalam bentuk yang bisa langsung dipakai kode lain: **pilihan, skor, atau probabilitas**, beserta tingkat keyakinan. Ia bukan chatbot dan tidak menulis paragraf.

| Batas keras | Nilai |
|---|---|
| Model inti | ≤ 40 juta parameter |
| Jalur cepat tanpa LLM | < 500 ms di CPU 8GB (target) |
| Kalibrasi | ECE < 0,15 |
| RAM puncak | < 1,5 GB |
| Jaringan di `jeumpa-core` | nol |

> **Status: rencana.** Belum ada implementasi; lima crate masih kerangka kosong. Angka di atas adalah target, bukan hasil pengukuran.

## Filosofi

Bungong Jeumpa, bunga identitas Aceh.

## Ceklist tahapan pengembangan

Satu fase, satu gate. Fase dicentang penuh hanya kalau gate lulus: tes hijau, angka tercatat di `runs/<sesi>/metrics.json`, `USABLE.md` ditulis, dijelaskan ke pemilik, dan pesan commit memuat angka. Kotak per langkah boleh dicentang bertahap.

Progres: **1 dari 9 fase** lulus gate (Fase 0).

### Fase 0 · Fondasi
- [x] `tensor.rs` beserta tes
- [x] `ops.rs`: matmul, softmax, layernorm, dengan tes numerik
- [x] `nn.rs`: Linear, MLP, SGD, MSE
- [x] XOR konvergen
- [x] `train/kaggle/runner.py` (kerangka)
- [x] `runs/000-baseline/`
- [x] `USABLE.md` jeumpa-core
- [x] **Gate 0 lulus**

### Fase 1 · Transformer
- [ ] attention, multi-head, RoPE
- [ ] model bahasa tingkat karakter
- [ ] `replay.rs`
- [ ] **Gate 1 lulus**

### Fase 2 · Kuantisasi
- [ ] dequantisasi Q4_0
- [ ] kernel ternary
- [ ] tabel banding tiga format
- [ ] **Gate 2 lulus**

### Fase 3 · Decision engine
- [ ] head choice, score, noul
- [ ] kalibrasi suhu (ECE < 0,15)
- [ ] conformal, abstain, unbound
- [ ] router aksara
- [ ] pemuat ONNX lewat `ort`
- [ ] **Gate 3 lulus**

### Fase 4 · NCM
- [ ] tokenizer residual VQ bertingkat
- [ ] generator block-diagonal
- [ ] sampler 12 langkah
- [ ] inference di Rust
- [ ] sesi Kaggle pertama, kedua, ketiga
- [ ] **Gate 4 lulus**

### Fase 5 · Hierarkis
- [ ] head membaca kode lapisan tengah
- [ ] berhenti lebih awal lewat conformal
- [ ] laporan langkah berbanding akurasi
- [ ] **Gate 5 lulus**

### Fase 6 · Pasar
- [ ] port Kronos-small
- [ ] backtester dan tes anti-leakage
- [ ] risk gate
- [ ] **Gate 6 lulus**

### Fase 7 · Serve
- [ ] axum kompatibel OpenAI
- [ ] ekspor ONNX
- [ ] WASM dan halaman statis
- [ ] **Gate 7 lulus**

### Fase 8 · Agen
- [ ] loop perkakas di sandbox
- [ ] diff review
- [ ] audit log
- [ ] **Gate 8 lulus**

### Prasyarat yang menunggu
- [ ] Konfirmasi spek laptop: RAM, CPU, sistem operasi
- [ ] Repo Hugging Face privat bernama `jeumpa`
- [x] Repo GitHub `jeumpa`
- [ ] Verifikasi akun Kaggle untuk akses GPU

Tidak masuk versi pertama: OCR dan vision, GGUF, aplikasi mobile native, MoE penuh.

Ceklist ini dicerminkan dari [`TODO.md`](TODO.md). Kalau keduanya berbeda, `TODO.md` yang berlaku.

## Struktur repo

```
jeumpa/
├── crates/
│   ├── jeumpa-core/      tensor · operasi · Q4 · ternary · determinisme
│   ├── jeumpa-decide/    head keputusan · kalibrasi · conformal · router
│   ├── jeumpa-ncm/       tokenizer + generator (inference)
│   ├── jeumpa-market/    Kronos · backtester · risk gate
│   └── jeumpa-serve/     API kompatibel OpenAI · CLI · WASM
├── train/                Python HANYA di sini (ADR-0002)
├── docs/                 arsitektur · design · blueprint · criteria · ADR
├── configs/              konfigurasi model dan dataset
├── schemas/              skema JSON keluaran keputusan
├── runs/                 catatan tiap percobaan
├── assets/               banner dan ilustrasi
├── scripts/              bench.sh · verify.sh · sync-remotes.sh
└── AGENTS.md             piagam dan aturan kerja
```

## Mulai

Belum ada yang bisa dijalankan. Setelah Fase 0:

```bash
cargo test                    # tes numerik untuk tensor dan operasi
cargo run -p jeumpa-serve     # menyapa, bukan melayani apa pun
./scripts/verify.sh           # fmt + clippy + test
```

## Dokumentasi

| Berkas | Isi |
|---|---|
| [architecture.md](docs/architecture.md) | trait, lapisan, invarian |
| [design.md](docs/design.md) | keputusan beserta alasannya |
| [blueprint.md](docs/blueprint.md) | urutan pembangunan |
| [criteria.md](docs/criteria.md) | syarat lulus tiap gate |
| [api.md](docs/api.md) | endpoint dan bentuk JSON |
| [data.md](docs/data.md) | aturan dataset dan anti-kebocoran |
| [testing.md](docs/testing.md) | matriks tes dan toleransi |
| [security.md](docs/security.md) | aset, ancaman, penjaganya |
| [ops-kaggle.md](docs/ops-kaggle.md) | checklist sesi GPU |
| [glossary.md](docs/glossary.md) | istilah AI sederhana |
| [mirrors.md](docs/mirrors.md) | cermin GitLab dan Codeberg |
| [adr/](docs/adr/) | catatan keputusan |

## Berkontribusi

Baca [CONTRIBUTING.md](CONTRIBUTING.md) untuk alurnya, [AGENTS.md](AGENTS.md) untuk aturan yang mengikat, dan [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md) untuk aturan pergaulan.

Ringkasnya: Rust untuk inti, Python hanya di `train/`, tanpa angka tanpa bukti, tanpa jaringan di jalur inti, tanpa menyentuh uang nyata. Laporan bahwa sesuatu **tidak** bekerja tetap dihitung sebagai kontribusi.

## Lisensi dan kredit

Apache-2.0. Lihat [LICENSE](LICENSE).

Dibuat oleh **Mulky Malikul Dhaher**.
