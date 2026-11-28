# Arsitektur

## Bentuk yang mengikat

Tiga trait menahan seluruh sistem. Karena ketiganya trait, runtime tidak
peduli apakah kode datang dari teks, dari candle, atau dari gambar.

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

Implementasinya: `NcmCodec` (residual VQ) dan `KronosCodec` (BSQ) untuk
Codec; `NcmGenerator` dan `KronosTransformer` untuk Predictor;
`LinearHead` untuk Decider.

## Lapisan

```
serve  →  orkestrasi  →  { decide, ncm, market }  →  core
```

Tidak ada crate yang bergantung pada `serve`. Inti bisa diuji tanpa
membuka port apa pun.

## Aliran satu keputusan

```
router → codec → predictor (level 0..K) → decider → kalibrasi
       → conformal → risk gate → keluaran
```

Berhenti lebih awal terjadi setelah conformal: bila set berukuran satu,
lapisan berikutnya tidak dihitung.

## Invarian yang tidak boleh dilanggar

1. Inti tidak melakukan I/O jaringan.
2. Setiap keputusan mencatat hash konfigurasi dan versi model.
3. Decider tidak pernah memanggil LLM.
4. Tidak ada fitur yang membaca waktu melebihi sekarang.
5. Model inti tidak lebih dari 40 juta parameter.

## Determinisme

Replay dilakukan dengan mencatat tiga hal: hash model, hash konfigurasi,
dan input mentah. Hasilnya wajib identik. Kalau tidak identik, itu bug —
bukan sifat bawaan bilangan pecahan.
