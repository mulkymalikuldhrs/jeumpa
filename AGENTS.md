# AGENTS.md — aturan proyek Jeumpa

Dokumen ini mengikat semua yang bekerja di repo ini: manusia, asisten AI,
dan proses otomatis. Kalau kamu agen yang baru masuk, baca sampai habis
sebelum menyentuh berkas apa pun.

Alasan dokumen ini ada bukan birokrasi. Jeumpa dulu tumbuh liar tanpa
ditanam; sekarang ia sulit ditemukan. Yang tidak dicatat akan hilang.

---

## 1. Piagam

Delapan baris. Setiap baris punya padanan teknis, dan setiap padanan
punya cara mengujinya.

1. **Keputusan sebelum penjelasan.** — Jalur tanpa LLM < 500 ms.
2. **Berlapis, dan berhenti saat cukup.** — Jumlah langkah dilaporkan.
3. **Model kecil, sistem besar. Batas 40M.** — Dijaga tes, bukan niat.
4. **Bisa diputar ulang persis, atau tidak dihitung.** — Replay identik.
5. **Setiap tahap berguna — tulis untuk apa.** — `USABLE.md` wajib.
6. **Tanpa server, tanpa akun, tanpa jaringan.** — Uji offline penuh.
7. **Tanpa angka, tanpa klaim.** — Angka wajib punya bukti di `runs/`.
8. **Terbuka, tercatat, bisa diukir ulang.** — Apache-2.0, satu ADR per
   keputusan besar.

Kalau sebuah keputusan bertabrakan dengan piagam, piagam yang menang.
Kalau piagam terasa salah, ubah piagamnya lewat ADR — jangan diam-diam
dilanggar.

---

## 2. Batas keras

Angka-angka ini bukan saran. Melewatinya berarti desainnya yang salah.

| Batas | Nilai |
|---|---|
| Model inti | ≤ 40 juta parameter |
| Jalur cepat tanpa LLM | < 500 ms pada CPU 8GB |
| Kalibrasi (ECE) | < 0,15 pada set validasi |
| RAM puncak | < 1,5 GB |
| Dependensi jaringan di `jeumpa-core` | **nol** |
| `unsafe` | tidak dipakai di versi pertama |

---

## 3. Pembagian bahasa

- **Rust** — inti, inference, serving, agen, semua yang dikirim ke pengguna.
- **Python** — hanya di `train/`, hanya untuk training dan evaluasi.
- **Kontrak antara keduanya: ONNX.** Latih di Python, ekspor, jalankan di Rust.

Kalau kamu tergoda menaruh logika produk di Python karena "lebih cepat
ditulis", berhenti. Itu melanggar ADR-0002.

---

## 4. Aturan kerja

**Sebelum commit:**

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test --all
```

Ketiganya wajib hijau. `./scripts/verify.sh` menjalankan semuanya.

**Yang tidak boleh:**

- Menambah dependensi tanpa satu paragraf alasan di ADR.
- Menulis angka performa di dokumentasi tanpa bukti di `runs/`.
- Menyentuh data uang nyata. Menambah eksekusi otomatis.
- Menyimpan model besar, data mentah, atau kredensial di repo.
- Membuat `jeumpa-core` butuh jaringan, dalam bentuk apa pun.
- Memakai paket berlisensi nonkomersial (misalnya `vegaml-learn`).

**Yang selalu boleh:**

- Bilang "tidak tahu". Itu keluaran yang sah, bukan kegagalan.
- Menolak tugas yang melanggar piagam, dan menjelaskan alasannya.
- Menulis laporan bahwa sesuatu **tidak** bekerja. Itu kontribusi.

---

## 4b. Graphify (wajib)

Setiap agen yang bekerja di repo ini **wajib** memakai graphify untuk
memahami kode sebelum menyentuh berkas, dan **wajib** memperbarui graph
setelah perubahan.

- **Sebelum bekerja:** baca `graphify-out/GRAPH_REPORT.md` (dan query
  `graphify-out/graph.json` bila perlu) untuk memahami struktur dan
  ketergantungan. Jangan tebak dari nama berkas.
- **Setelah perubahan:** jalankan ulang ekstraksi dan clustering:
  ```bash
  graphify extract . --code-only
  graphify cluster-only . --no-label
  ```
  (untuk perubahan dokumen/gambar, jalankan tanpa `--code-only` agar
  pass semantik ikut.)
- **Sebelum commit:** pastikan `graphify-out/GRAPH_REPORT.md` mencerminkan
  perubahan terbaru. Jangan commit perubahan kode tanpa memperbarui graph.
- **Jangan** mengedit berkas di `graphify-out/` secara manual; semuanya
  keluaran alat.

## 5. Kredensial

Kredensial hanya hidup di Secrets: Kaggle Secrets, atau Secrets aplikasi.
Tidak di kode, notebook, commit, log, atau chat.

Kalau seseorang menempelkan token atau API key ke dalam percakapan:
jangan pakai, jangan ulangi, jangan tulis ke berkas. Minta mereka
memindahkannya ke Secrets.

Kalau kamu menemukan kredensial di repo, itu insiden: laporkan, jangan
perbaiki diam-diam.

---

## 6. Gate

Satu fase, satu gate. Gate lulus hanya kalau **kelimanya** ada:

1. Tes hijau.
2. Angka tercatat di `runs/<sesi>/metrics.json`.
3. `USABLE.md` ditulis: bisa dipakai untuk apa, belum bisa untuk apa,
   jangan dipakai untuk apa.
4. Dijelaskan ke pemilik, dengan bahasa yang bisa diulang.
5. Pesan commit memuat angka.

Kurang satu, gate belum lulus — walaupun kodenya jalan. Kode yang jalan
tapi tidak bisa dijelaskan akan jadi hutang yang dibayar nanti.

Hasil negatif yang **terukur** tetap lulus gate. Yang tidak lulus adalah
hasil yang tidak diukur sama sekali.

---

## 7. Cara menulis

- Kode dan komentar: Inggris singkat.
- Dokumentasi: Indonesia sederhana.
- Penjelasan teknis: analogi dulu, rumus kemudian.
- Pesan commit: `tipe(lingkup): kalimat`, misalnya
  `feat(core): matmul dan tes numerik`.
- Satu fase satu branch, satu gate satu tag.

---

## 8. Yang tidak akan dibangun

Daftar ini sama pentingnya dengan daftar yang dibangun.

AGI · LLM miliaran parameter dari nol · trading frekuensi tinggi ·
eksekusi uang nyata otomatis · aplikasi mobile native · OCR dan vision
di versi pertama · dukungan penuh ratusan bahasa.

Kalau sebuah ide baru terasa mendesak, tulis di `TODO.md` bagian
"nanti", bukan di kode.

---

## 9. Etika

- Uang nyata tidak dieksekusi otomatis. Selalu ada manusia yang menekan
  tombol, sampai minimal tiga bulan paper trading lolos.
- Model tidak mengubah bobot utamanya di produksi. Hanya lapisan
  keputusan, hanya setelah menang di evaluasi, dengan rollback siap.
- Kode yang ditulis otonom berjalan di sandbox; hasilnya berupa diff
  yang direview manusia.
- Kalau backtest terlihat bagus, curigai kebocoran data dulu. Jangan
  bersyukur.

---

## 10. Kalau ragu

Berhenti. Tulis pertanyaannya di `runs/` sebagai catatan terbuka. Jangan
menebak pada hal yang menyangkut uang, kredensial, atau angka performa.

Bertanya lebih murah daripada membangun di atas asumsi yang salah.
