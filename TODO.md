# TODO

## Sekarang
- [ ] Konfirmasi spek laptop: RAM, CPU, sistem operasi
- [ ] Buat repo Hugging Face privat bernama `jeumpa`
- [x] Buat repo GitHub `jeumpa`
- [ ] Verifikasi akun Kaggle untuk akses GPU

## Fase 0 · Fondasi
- [x] `tensor.rs` beserta tes
- [x] `ops.rs`: matmul, softmax, layernorm, dengan tes numerik
- [x] `nn.rs`: Linear, MLP, SGD, MSE
- [x] XOR konvergen
- [x] `train/kaggle/runner.py` (kerangka)
- [x] `runs/000-baseline/`
- [x] `USABLE.md` jeumpa-core (ditulis)
- [x] **Gate 0 lulus**

## Fase 1 · Transformer
- [ ] attention, multi-head, RoPE
- [ ] model bahasa tingkat karakter
- [ ] `replay.rs`

## Fase 2 · Kuantisasi
- [ ] dequantisasi Q4_0
- [ ] kernel ternary
- [ ] tabel banding tiga format

## Fase 3 · Decision
- [ ] head choice, score, noul
- [ ] kalibrasi suhu
- [ ] conformal, abstain, unbound
- [ ] router aksara
- [ ] pemuat ONNX lewat `ort`

## Fase 4 · NCM
- [ ] tokenizer residual VQ bertingkat
- [ ] generator block-diagonal
- [ ] sampler 12 langkah
- [ ] inference di Rust
- [ ] sesi Kaggle pertama, kedua, ketiga

## Fase 5 · Hierarkis
- [ ] head membaca kode lapisan tengah
- [ ] berhenti lebih awal lewat conformal
- [ ] laporan langkah berbanding akurasi

## Fase 6 · Pasar
- [ ] port Kronos-small
- [ ] backtester dan tes anti-leakage
- [ ] risk gate

## Fase 7 · Serve
- [ ] axum kompatibel OpenAI
- [ ] ekspor ONNX
- [ ] WASM dan halaman statis

## Fase 8 · Agen
- [ ] loop perkakas di sandbox
- [ ] diff review
- [ ] audit log

## Bukan untuk versi pertama
- [ ] OCR dan vision
- [ ] GGUF
- [ ] aplikasi mobile native
- [ ] MoE penuh
