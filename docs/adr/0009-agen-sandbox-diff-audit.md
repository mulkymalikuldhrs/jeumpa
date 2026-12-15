# ADR-0009: Agen berjalan di sandbox, semua perubahan menjadi diff, dan setiap langkah masuk audit log

- Status: diterima
- Tanggal: 2026-12-13
- Prinsip terkait: #8 (tanpa angka tanpa bukti), #9 (terbuka dan tercatat)

## Konteks

Gate 7 meminta tiga hal: sandbox yang membatasi filesystem dan network,
semua perubahan menjadi diff, serta audit log dan review manusia. `AGENTS.md`
§9 sudah menetapkan bahwa perubahan agen berjalan di sandbox dan
menghasilkan diff untuk review, tetapi belum ada kode yang menegakkannya.
Jalur keputusan Fase 6 (`jeumpa-serve`) sudah lulus dengan batas dan tidak
boleh berubah karena pekerjaan ini.

## Keputusan

Kita memilih crate baru `jeumpa-agent` dengan lima modul kecil (`sandbox`,
`diff`, `audit`, `agent`, `action`) dan satu CLI. `sandbox` membatasi satu akar direktori: jalur absolut, `..`,
`.jeumpa/`, dan symlink keluar ditolak; berkas harus teks UTF-8 dan
maksimum 256 KiB. `diff` menghasilkan unified diff tiga baris konteks tanpa
dependensi. `audit` menulis satu baris JSON per langkah ke
`.jeumpa/audit.jsonl` dengan rantai hash SHA-256
(`seq|time|action|txn|detail|prev`). `agent` menyusun alur usul → review →
terapkan: `plan` tidak menyentuh berkas kerja, `apply` menolak tanpa review
`approve` dan menolak bila hash dasar berkas berubah.

Tidak ada dependensi pihak ketiga baru: SHA-256 dari `jeumpa-core` dan
pembaca JSON dari `jeumpa-onnx`. Crate ini tidak dipakai `jeumpa-serve` dan
tidak mengubah jalur keputusan.

## Alternatif yang ditolak

- Menaruh agen di dalam `jeumpa-serve` — karena menjalankan alat tulis
  berkas di proses yang melayani prediksi menambah permukaan risiko pada
  jalur keputusan yang sudah stabil.
- Memakai pustaka diff atau audit pihak ketiga — karena kebutuhannya kecil,
  dan setiap dependensi baru butuh ADR, lisensi, serta audit sendiri.
- Menerapkan perubahan langsung tanpa review — karena itu melanggar
  `AGENTS.md` §9 dan tidak bisa dibuktikan dengan artefak.
- Menerapkan diff dengan `patch` — karena diff untuk dibaca manusia, bukan
  kotak surat; penerapan memakai rencana dan hash dasar, sehingga konteks
  yang tidak cocok tidak pernah menulis separuh.

## Konsekuensi

Baik: setiap perubahan punya diff yang bisa dibaca, urutan langkah terlihat
di satu berkas, dan menyunting audit log membuat rantai gagal dibuka.

Buruk: sandbox ini membatasi pustaka, bukan kernel; ia bukan jail OS.
Penerapan tidak atomik terhadap galat disk. Review hanya nama, bukan
identitas terautentikasi. Hanya teks; tidak ada diff biner atau rename.

Yang harus diubah: kode yang butuh lebih dari 256 KiB per berkas atau lebih
dari 32 operasi harus memecah rencana, bukan menaikkan batas diam-diam.

## Cara memverifikasi

- `cargo test -p jeumpa-agent`: 34 tes, termasuk penolakan `..`, jalur
  absolut, `.jeumpa/`, symlink keluar, apply sebelum review, berkas basi,
  audit yang disunting, dan loop pemilih tindakan.
- `./scripts/agent-sandbox.sh`: alur penuh di dalam `unshare -rn` setelah
  probe keluar gagal; bukti di `runs/023-agent-sandbox/`.
- `./scripts/agent-action-loop.sh`: loop pemilih tindakan berbasis aturan di
  dalam `unshare -rn`; bukti di `runs/024-action-loop/`.
- `tests/no_network.rs` memeriksa bahwa sumber crate tidak memakai API
  jaringan.

Tinjau ulang bila agen perlu menulis binari, menjalankan perintah shell,
atau bila review perlu identitas terautentikasi.
