# Blueprint — urutan pembangunan

Aturan: tidak ada modul dibangun sebelum dependensinya lulus gate.

## Fase 0 · Fondasi (minggu 1)
1.  `jeumpa-core/src/tensor.rs`  — bentuk, indeks, reshape
2.  `jeumpa-core/src/ops.rs`     — matmul, softmax, layernorm
3.  `jeumpa-core/src/nn.rs`      — Linear, MLP, SGD, MSE
4.  contoh XOR sampai konvergen
5.  `scripts/bench.sh`           — ukur kecepatan dan RAM
6.  `train/kaggle/runner.py`     — kerangka resume dan unggah
→ Gate 0

## Fase 1 · Transformer (minggu 2–3)
7.  attention, multi-head, RoPE, residual
8.  model bahasa kecil tingkat karakter, dilatih di CPU
9.  `jeumpa-core/src/replay.rs`  — hash konfigurasi dan log keputusan
→ Gate 1

## Fase 2 · Kuantisasi (minggu 4)
10. dequantisasi Q4_0
11. kernel ternary (tambah, kurang, lewati)
12. tabel banding f32, Q4, dan ternary
→ Gate 2

## Fase 3 · Decision engine (minggu 5–6)
13. `jeumpa-decide/head.rs`        — choice, score, noul
14. `calibration.rs`               — suhu
15. `conformal.rs`                 — split-conformal
16. `abstain.rs`                   — abstain dan unbound
17. `router.rs`                    — deteksi aksara
18. pemuat encoder ONNX lewat `ort`
→ Gate 3

## Fase 4 · NCM (minggu 7–9)
19. `train/ncm/tokenizer.py`  — residual VQ bertingkat, nested dropout
20. `train/ncm/generator.py`  — block-diagonal, code corruption
21. sampler coarse-to-fine
22. inference di `jeumpa-ncm`
→ Gate 4a dan 4b

## Fase 5 · Hierarkis (minggu 10–11)
23. head membaca kode dari lapisan tengah
24. berhenti lebih awal dipicu conformal
25. laporan: langkah rata-rata berbanding akurasi
→ Gate 5

## Fase 6 · Pasar (minggu 12–13)
26. port Kronos-small
27. backtester: spread, fee, slippage
28. tes anti-leakage
→ Gate 6

## Fase 7 · Serve (minggu 14–15)
29. axum dan endpoint kompatibel OpenAI
30. ekspor head ke ONNX
31. WASM dan halaman statis
→ Gate 7

## Fase 8 · Agen (minggu 16–18)
32. loop perkakas di dalam sandbox
33. diff direview sebelum masuk
34. audit log
→ Gate 8
