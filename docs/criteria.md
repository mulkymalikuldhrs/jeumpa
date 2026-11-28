# Criteria — kapan dianggap selesai

Setiap gate wajib memenuhi lima hal: tes hijau, angka tercatat,
`USABLE.md`, dijelaskan ke pemilik, dan pesan commit memuat angka.
Kurang satu, gate belum lulus.

## Gate 0 · Fondasi
- [ ] `cargo test` hijau, minimal 12 tes
- [ ] matmul cocok dengan NumPy, galat di bawah 1e-5
- [ ] MLP belajar XOR, 4 dari 4 benar
- [ ] `runs/000-baseline/metrics.json` ada

## Gate 1 · Transformer
- [ ] loss turun minimal 50% dari nilai awal
- [ ] kode attention bisa ditunjuk baris per baris
- [ ] replay 100 kali menghasilkan angka identik

## Gate 2 · Kuantisasi
- [ ] galat Q4 terdokumentasi: median dan maksimum
- [ ] ternary lebih cepat dari f32 di mesin uji
- [ ] tabelnya ada di `runs/002-quant/metrics.json`

## Gate 3 · Decision engine
- [ ] ECE di bawah 0,15 pada set validasi
- [ ] tingkat abstain antara 5% dan 40% — bukan nol, bukan seratus
- [ ] jalur tanpa LLM di bawah 500 ms pada 8GB
- [ ] `unbound` menyala pada input di luar distribusi

## Gate 4a · Tokenizer
- [ ] galat rekonstruksi di bawah 0,35
- [ ] setiap lapisan merekonstruksi lebih baik dari lapisan sebelumnya
- [ ] sampel rekonstruksi bisa dibaca manusia

## Gate 4b · Generator
- [ ] selesai dalam 12 langkah
- [ ] entropi sampel wajar, tidak kolaps
- [ ] sampel disimpan di `runs/004-ncm/samples.txt`

## Gate 5 · Hierarkis
- [ ] langkah rata-rata turun minimal 30%
- [ ] akurasi turun maksimal 2 poin
- [ ] kurva langkah berbanding akurasi dilaporkan

Catatan: hasil negatif yang terukur tetap lulus gate. Yang tidak lulus
adalah hasil yang tidak diukur sama sekali.

## Gate 6 · Pasar
- [ ] backtest memakai spread, fee, dan slippage
- [ ] tes anti-leakage hijau
- [ ] hasil dilaporkan apa adanya, termasuk yang buruk

## Gate 7 · Serve
- [ ] endpoint kompatibel OpenAI menjawab satu permintaan
- [ ] halaman statis jalan di browser tanpa server
- [ ] inti tidak punya dependensi jaringan

## Gate 8 · Agen
- [ ] kode agen tidak bisa keluar dari sandbox
- [ ] setiap perubahan menghasilkan diff untuk direview
- [ ] audit log lengkap
