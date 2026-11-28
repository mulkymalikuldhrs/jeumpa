# Testing

| Tingkat | Yang diperiksa | Di mana | Wajib |
|---|---|---|---|
| Unit | tensor, operasi, kuantisasi | `cargo test` | tiap commit |
| Numerik | cocok dengan referensi NumPy | `tests/numeric.rs` | ya |
| Integrasi | satu alur ujung ke ujung | `tests/e2e.rs` | tiap gate |
| Replay | seratus keputusan identik | `tests/replay.rs` | tiap gate |
| Anti-leakage | tidak ada fitur masa depan | `tests/leakage.rs` | sebelum backtest |
| Batas | model di bawah 40M, inti tanpa jaringan | `tests/limits.rs` | tiap gate |
| Manual | dijalankan di laptop dan HP | oleh pemilik | tiap gate |

## Toleransi

- f32 berbanding referensi: galat relatif di bawah 1e-5
- Q4 berbanding f32: dilaporkan apa adanya, tidak dipaksa kecil
- Replay: identik persis

## Yang tidak diuji dengan angka

Penjelasan, dokumentasi, dan pilihan kata. Untuk itu cukup review manusia.
Berpura-pura punya tes untuk hal yang tidak bisa dites membuat kita lengah.

## Perintah

```bash
cargo test
cargo test --release -- --nocapture
./scripts/verify.sh      # fmt, clippy, test
```
