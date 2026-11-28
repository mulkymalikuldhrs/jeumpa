# USABLE.md — jeumpa-core (Fase 0)

## Bisa dipakai untuk apa
- Tensor 2D sederhana (`Tensor`) dengan data flat + bentuk.
- Operasi: `matmul`, `add_bias`, `relu`, `softmax`, `layernorm`.
- Lapisan: `Linear`, `Mlp` (satu hidden layer).
- Pelatihan: `train_xor` menghasilkan MLP yang konvergen (loss akhir ~4,8e-13, max abs err ~8,3e-7) dalam 2000 epoch, lr 0,5, seed 42.
- Metrik tercatat di `runs/000-baseline/metrics.json`.

## Belum bisa untuk apa
- Belum ada autograd umum; gradien ditulis manual per model.
- Belum ada Q4/ternary, determinisme lintas mesin belum diuji.
- Belum ada I/O model (simpan/muat).
- Belum dipakai crate lain (decide/ncm/market/serve masih kerangka).

## Jangan dipakai untuk apa
- Jangan dipakai untuk inference produksi atau keputusan uang.
- Jangan klaim performa di luar angka di `runs/000-baseline/metrics.json`.