# Data

## Catatan dataset

Setiap dataset dicatat di `configs/datasets.yaml`:

```yaml
tinystories:
  source: hf://roneneldan/TinyStories
  revision: <commit-hash>
  sha256: <hash-setelah-unduh>
  license: cdla-sharing-1.0
  used_for: ncm-pretrain
  local_path: data/tinystories     # tidak masuk git
```

## Enam aturan

1. Selalu kunci revisi. Tidak pernah "yang terbaru", karena repo bisa
   berubah tanpa memberi tahu.
2. Hash wajib. Berkas dengan hash berbeda dianggap dataset lain.
3. Data mentah tidak masuk git. Hanya catatan, tautan, dan skrip unduh.
4. Untuk data pasar, simpan OHLCV apa adanya. Semua fitur dihitung di
   kode, supaya bisa diaudit.
5. Log keputusan disimpan sebagai JSONL append-only, satu baris per
   keputusan, dengan hash model dan konfigurasi.
6. Log mentah disimpan minimal 90 hari sebelum diringkas.

## Anti-leakage

- Fitur pada waktu `t` hanya boleh memakai data sampai `t`.
- `assert_no_lookahead(features, timestamps)` dipanggil di setiap
  backtest. Kalau gagal, backtest dibatalkan, bukan diperingatkan.
- Pembagian data selalu urut waktu, tidak pernah acak.
- Kalau hasil backtest bagus, periksa kebocoran dulu sebelum bersyukur.
