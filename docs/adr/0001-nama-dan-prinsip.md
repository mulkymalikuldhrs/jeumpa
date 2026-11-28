# ADR-0001: Nama Jeumpa dan delapan prinsip

- Status: diterima
- Tanggal: 2026-11-28
- Prinsip: #1 sampai #8

## Konteks
Proyek butuh nama yang tetap benar saat arsitekturnya berubah. Usulan awal
`Jeumpa-predictive-ncm-decision` adalah deskripsi, bukan nama; ia akan
salah begitu NCM diganti atau lapisan keputusan dipisah.

## Keputusan
Nama proyek: jeumpa. Tiga kata itu menjadi tagline, bukan nama. Delapan
sifat bunga jeumpa menjadi delapan prinsip rekayasa, masing-masing dengan
aturan yang bisa diuji.

## Alternatif yang ditolak
- `Jeumpa-predictive-ncm-decision` — panjang, dan menyebut teknologi
- Nama netral seperti `mini-ai` — tidak menjelaskan apa pun
- Nama bunga lain — tidak punya kaitan dengan sifat yang kita butuhkan

## Konsekuensi
Baik: nama pendek, bermakna, tahan perubahan; prinsip jadi alat
memutuskan, bukan hiasan.
Buruk: orang perlu dijelaskan artinya sekali.
Yang harus diubah: semua crate memakai awalan `jeumpa-`.

## Verifikasi
Tinjau di Gate 3: apakah prinsipnya benar-benar dipakai untuk memutuskan?
Kalau ada prinsip yang tidak pernah dipakai, hapus.
