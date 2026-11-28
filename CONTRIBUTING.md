# Berkontribusi

Terima kasih sudah mampir. Proyek ini kecil, sengaja lambat, dan belum punya
kode yang bisa dijalankan — jadi kabar baiknya: **tidak ada warisan rumit yang
harus kamu pahami lebih dulu**.

Jeumpa dulu tumbuh liar tanpa ditanam. Sekarang ia sulit ditemukan. Yang tidak
dirawat akan hilang, dan yang tidak dicatat akan diulang dari nol. Karena itu
kontribusi di sini bukan cuma soal kode — mencatat juga termasuk.

---

## Empat cara membantu, dari yang paling ringan

**1. Laporkan yang tidak bekerja.** Satu laporan bug yang jelas lebih berharga
daripada sepuluh bintang. Pakai templat issue; sertakan versi, sistem operasi,
dan apa yang kamu harapkan terjadi.

**2. Kirim angka.** Punya laptop, HP, atau Raspberry Pi? Jalankan
`./scripts/bench.sh` lalu kirim hasilnya beserta spek mesin. Tabel benchmark
yang jujur dengan mesin lemah justru yang paling berguna, karena di situlah
proyek ini dijanjikan berjalan.

**3. Perbaiki dokumen.** Kalau ada paragraf yang kamu baca dua kali dan masih
bingung, itu bug. Tulis ulang, kirim PR. Tidak perlu izin.

**4. Tulis kode.** Baca dulu bagian di bawah. Kodenya Rust, dan setiap baris
yang masuk harus bisa dijelaskan.

---

## Sebelum menyentuh apa pun

Tiga berkas ini bukan formalitas — isinya yang menentukan apakah PR-mu diterima:

| Berkas | Untuk apa |
|---|---|
| [`AGENTS.md`](AGENTS.md) | piagam delapan baris, batas keras, definisi "gate lulus" |
| [`docs/criteria.md`](docs/criteria.md) | kapan sebuah fase dianggap selesai |
| [`docs/architecture.md`](docs/architecture.md) | invarian yang tidak boleh dilanggar |

Kalau setelah membacanya kamu merasa piagamnya yang salah, jangan diam-diam
melanggarnya. Ajukan ADR untuk mengubah piagamnya. Itu justru kontribusi yang
bagus.

---

## Alur kerja

```bash
# 1. fork, lalu
git clone https://github.com/<kamu>/jeumpa.git
cd jeumpa

# 2. satu cabang, satu tujuan
git checkout -b feat/core-matmul

# 3. tulis, lalu pastikan hijau
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test --all
# atau semuanya sekaligus:
./scripts/verify.sh

# 4. commit, push, buka pull request
```

**Satu PR, satu tujuan.** PR yang memperbaiki bug sekaligus merapikan format
sulit direview, dan review yang sulit akan menggantung. Pecah jadi dua.

**Jangan pernah** mengirim kredensial, model, atau data mentah. Lihat
[`docs/security.md`](docs/security.md).

---

## Standar yang dijaga

**Kode.** Rust 2021, tanpa `unsafe` di versi pertama, tanpa dependensi baru
tanpa alasan tertulis. Komentar dan nama dalam bahasa Inggris singkat. `cargo
fmt` menentukan gaya, bukan selera.

**Angka.** Setiap klaim performa harus disertai cara mengukurnya: perintah,
spek mesin, dan berkas hasil di `runs/<sesi>/metrics.json`. "Lebih cepat" tanpa
angka akan diminta angkanya, bukan ditolak langsung — tapi tidak akan digabung
sebelum angkanya ada.

**Dokumentasi.** Bahasa Indonesia sederhana, seperti [`README.md`](README.md).
Analogi dulu, rumus kemudian. Kalau kamu perlu rumus untuk menjelaskan sesuatu
kepada pembaca pertama kali, itu tanda penjelasannya belum selesai.

**Commit.** `tipe(lingkup): kalimat`, misalnya `feat(core): matmul dan tes
numerik`. Tipe yang dipakai: `feat`, `fix`, `docs`, `test`, `refactor`,
`perf`, `chore`.

---

## Gate: kapan pekerjaan dianggap selesai

Satu fase, satu gate, lima syarat. Kurang satu, belum lulus — walaupun kodenya
jalan.

1. Tes hijau.
2. Angka tercatat di `runs/`.
3. `USABLE.md` ditulis: bisa dipakai untuk apa, belum bisa untuk apa, jangan
   dipakai untuk apa.
4. Bisa dijelaskan ulang dengan bahasa sendiri.
5. Pesan commit memuat angka.

Hasil negatif yang **terukur** tetap lulus. Yang tidak lulus adalah hasil yang
tidak diukur sama sekali.

---

## Yang selalu diterima

- Tes yang menemukan bug nyata.
- Laporan bahwa sesuatu **tidak** bekerja.
- Angka benchmark dengan spek mesin lengkap.
- Perbaikan dokumentasi yang membingungkan.
- Terjemahan yang membuat proyek ini bisa dibaca lebih banyak orang.
- ADR yang berani membantah keputusan lama, dengan alasan.

## Yang ditolak

- Klaim performa tanpa angka.
- Dependensi baru tanpa satu paragraf alasan.
- Perubahan yang membuat `jeumpa-core` butuh jaringan, dalam bentuk apa pun.
- Model di atas 40 juta parameter tanpa ADR.
- Paket berlisensi nonkomersial.
- Kode yang hanya jalan kalau ada GPU.
- Menyentuh uang nyata atau menambah eksekusi otomatis.

---

## Melaporkan bug

Judul yang berguna: `matmul salah untuk ukuran ganjil`, bukan `error`.

Isi yang berguna:

```
Versi / commit :
Sistem         : (mis. Fujitsu LifeBook, i5-8250U, 8GB, Ubuntu 24.04)
Perintah       :
Harapan        :
Kenyataan      :
Sudah dicoba   :
```

Kalau menyangkut angka, sertakan nilai yang kamu dapat dan yang kamu harapkan,
beserta toleransinya.

---

## Mengirim angka benchmark

Tempel di PR atau issue, dengan format ini:

```
Mesin    : AMD Ryzen 5 5500U, 16GB, Linux 6.8
Model    : jeumpa-kecil-q4 (12,4M param)
Perintah : ./scripts/bench.sh --model kecil --quant q4
Hasil    : 92 ms/token, puncak RAM 640 MB, 10 putaran
Catatan  : turbo mati, colok listrik
```

Tanpa spek mesin, angkanya tidak bisa dibandingkan dengan apa pun.

---

## Menulis ADR

Kalau perubahanmu mengubah arsitektur, menambah dependensi, atau membatalkan
keputusan lama, tambahkan satu berkas di `docs/adr/` mengikuti
[`0000-template.md`](docs/adr/0000-template.md). Nomor berikutnya, judul
singkat, lalu: konteks, keputusan, akibat, dan apa yang akan membuat keputusan
ini salah.

ADR yang jujur menyebut kelemahannya sendiri lebih berguna daripada ADR yang
terdengar yakin.

---

## Etika

Proyek ini menyentuh uang, jadi ada aturan yang tidak bisa dinegosiasikan:

- Tidak ada eksekusi otomatis pada uang nyata. Selalu ada manusia yang menekan
  tombol.
- Kode yang ditulis otonom berjalan di sandbox; hasilnya berupa diff yang
  direview manusia.
- Kalau backtest terlihat bagus, curigai kebocoran data dulu.
- Model yang boleh abstain lebih berguna daripada model yang selalu yakin.

---

## Setelah PR-mu digabung

Namamu masuk ke [`CONTRIBUTORS.md`](CONTRIBUTORS.md). Kalau kamu lebih suka
tidak dicantumkan, bilang saja — itu juga dihormati.

---

## Kalau ragu

Buka issue berjudul `tanya: ...` dan tulis pertanyaannya. Bertanya lebih murah
daripada membangun di atas asumsi yang salah.

Terima kasih sudah membaca sampai sini. Itu sudah satu tanda niat baik.
