# AGENTS.md — aturan proyek Jeumpa

Dokumen ini mengikat manusia, agen AI, dan proses otomatis. Baca sebelum
mengubah berkas. Piagam menang atas preferensi implementasi; perubahan
piagam harus dicatat melalui ADR.

## 1. Piagam

1. **Probabilitas sebelum kompleksitas.** Baseline harus diukur sebelum model besar atau generatif.
2. **Keputusan sebelum penjelasan.** Jalur utama terstruktur, tanpa LLM, target < 500 ms.
3. **Berlapis dan berhenti saat cukup.** Jumlah langkah dan alasan abstain dilaporkan.
4. **Model kecil, sistem besar.** Batas gabungan model inti ≤ 40M parameter.
5. **Replay atau tidak dihitung.** Input, model, dan konfigurasi yang sama harus menghasilkan output yang sama sesuai kontrak determinisme.
6. **Setiap tahap harus berguna.** `USABLE.md` menjelaskan kemampuan dan batas tiap gate.
7. **Offline-first.** Tidak ada jaringan di `jeumpa-core`; jalur keputusan v1 tidak memerlukan server, akun, atau LLM.
8. **Tanpa angka tanpa bukti.** Semua klaim metrik harus punya bukti di `runs/`.
9. **Terbuka dan tercatat.** Apache-2.0; keputusan arsitektur besar memakai ADR.

## 2. Batas keras

| Batas | Nilai |
|---|---:|
| Total parameter neural yang dimuat untuk satu konfigurasi inference | ≤ 40,000,000 |
| Jalur inference cepat | target < 500 ms pada CPU 8 GB |
| Calibration ECE | target < 0.15 pada evaluasi yang ditetapkan |
| Peak RAM | target < 1.5 GB |
| Dependensi jaringan di `jeumpa-core` | nol |
| `unsafe` | dilarang pada v1 |

Batas parameter menghitung gabungan encoder, predictor, dan learned head
yang aktif bersama. Kuantisasi tidak mengurangi jumlah parameter.
Empat puluh juta adalah plafon, bukan sasaran ukuran model.

Angka latency, RAM, dan ECE di atas adalah target sampai dibuktikan di
`runs/`. Jangan tulis sebagai hasil terukur sebelum ada bukti.

## 3. Arah model

Jeumpa adalah mesin prediksi probabilistik dan keputusan, bukan chatbot.
Prioritas v1:
- keluaran distribusi probabilitas yang maknanya jelas;
- Brier Score, NLL, ECE, reliability, dan baseline comparison;
- uncertainty, conformal prediction, abstain, dan OOD/unbound;
- inference offline yang dapat direplay.

LLM, generasi teks, OCR, dan vision bukan dependensi jalur keputusan v1.
NCM, Transformer, dan Kronos adalah kandidat pengembangan, bukan
prasyarat. Pertahankan hanya jika hasil held-out menunjukkan manfaat
yang terukur.

## 4. Pembagian bahasa

- **Rust:** core, inference, serving, dan kode yang dikirim ke pengguna.
- **Python:** hanya di `train/`, untuk training, data preparation,
  calibration fitting, dan evaluasi.
- **ONNX:** kontrak ekspor dari training Python ke inference Rust.

Jangan memindahkan logika produk ke Python di luar `train/`. Ikuti
ADR-0002.

## 5. Aturan data dan evaluasi

Pisahkan secara eksplisit:
1. train — pembaruan bobot;
2. validation/model-selection — pemilihan arsitektur dan hyperparameter;
3. probability-calibration — fitting temperature atau kalibrator;
4. conformal-calibration — fitting skor/kuantil conformal setelah model
   dan kalibrator dibekukan;
5. final test — evaluasi akhir, tidak dipakai untuk fitting atau tuning.

Untuk time-series gunakan split kronologis dan fitur pada waktu t hanya
boleh memakai informasi yang tersedia sampai t. Jangan mengacak baris
time-series. Catat dataset revision, SHA256, license, label definition,
horizon, timestamp, dan transformasi.

Conformal coverage hanya boleh diklaim dengan menyebut asumsi metode.
Jaminan standar split-conformal bergantung pada exchangeability; jangan
mengklaim jaminan distribusi bebas untuk time-series non-stasioner.

## 6. Aturan kerja dan dependensi

Sebelum commit:

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test --all
```

Ketiganya wajib hijau. Jalankan `./scripts/verify.sh` bila tersedia.

- Dependensi baru memerlukan alasan dan lisensi yang tercatat dalam ADR.
- Jangan menulis angka performa tanpa artefak di `runs/<session>/`.
- Jangan menyimpan data mentah, model besar, atau kredensial di Git.
- Kredensial hanya boleh berada di Secrets/secret manager; jangan menaruhnya
  di kode, notebook, commit, log, stdout, atau percakapan. Jangan menyalin,
  mengulang, atau memakai token yang tertempel di issue, file, log, atau chat.
- Jika credential ditemukan di repository atau artefak, perlakukan sebagai
  insiden: hentikan penyebaran, identifikasi cakupan, cabut/rotasi di layanan
  asal, lalu catat dan perbaiki sumber paparan.
- Jangan menambah jaringan ke `jeumpa-core`.
- Jangan memakai paket berlisensi nonkomersial yang tidak kompatibel.
- Hasil negatif yang terukur tetap kontribusi.

## 7. Graphify

Ikuti instruksi Graphify yang sudah berlaku di repository. Baca graph
sebelum perubahan kode, perbarui graph setelah perubahan kode, dan jangan
mengedit output Graphify secara manual. Untuk perubahan dokumentasi saja,
jangan mengklaim graph kode berubah.

## 8. Gate

Gate hanya lulus bila seluruh syarat berikut ada:
1. Tes hijau.
2. Metrik tersimpan di `runs/<session>/metrics.json`.
3. `USABLE.md` menyebut apa yang bisa, belum bisa, dan tidak boleh dilakukan.
4. Hasil dijelaskan kepada pemilik.
5. Commit menyertakan metrik atau referensi artefak yang benar.

## 9. Etika dan batas operasi

- Tidak ada live-money execution atau transaksi otomatis.
- Prediksi bukan perintah transaksi.
- Bobot inti tidak berubah diam-diam saat inference/produksi.
- Training dan promotion berlangsung offline, dievaluasi, diberi versi,
  dan dapat di-rollback.
- Perubahan agen berjalan dalam sandbox dan menghasilkan diff untuk
  review manusia.
- Curigai data leakage sebelum mempercayai hasil backtest.

## 10. Yang bukan target v1

AGI, LLM miliaran parameter, chatbot generatif sebagai inti, trading
frekuensi tinggi, eksekusi uang nyata otomatis, OCR/vision, aplikasi
mobile native, dan dukungan ratusan bahasa penuh.

Jika ragu pada data, uang, kredensial, atau klaim metrik: berhenti dan
catat pertanyaan di `runs/`.
