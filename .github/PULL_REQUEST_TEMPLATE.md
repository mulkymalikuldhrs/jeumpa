## Apa yang berubah

<!-- Satu atau dua kalimat. Apa masalahnya, dan apa yang kamu lakukan. -->

## Mengapa

<!-- Kenapa cara ini, bukan cara lain. Kalau ada alternatif yang kamu tolak, sebutkan. -->

## Jenis

- [ ] Perbaikan bug
- [ ] Fitur baru
- [ ] Tes
- [ ] Dokumentasi
- [ ] Performa / benchmark
- [ ] Refactor tanpa perubahan perilaku

## Pemeriksaan

- [ ] `cargo fmt --check` bersih
- [ ] `cargo clippy --all-targets -- -D warnings` bersih
- [ ] `cargo test --all` hijau
- [ ] Tidak menambah dependensi (atau: sudah dijelaskan di bawah)
- [ ] Tidak membuat `jeumpa-core` butuh jaringan
- [ ] Model tetap ≤ 40 juta parameter
- [ ] Tidak ada kredensial, model, atau data mentah di commit ini

## Angka

<!-- Wajib kalau menyentuh performa. Hapus bagian ini kalau tidak relevan.

Mesin    :
Perintah :
Sebelum  :
Sesudah  :
-->

## Gate

<!-- Kalau PR ini menutup sebuah fase, isi kelimanya. Lihat AGENTS.md bagian 6. -->

- [ ] Tes hijau
- [ ] Angka tercatat di `runs/`
- [ ] `USABLE.md` ditulis
- [ ] Bisa dijelaskan ulang dengan bahasa sendiri
- [ ] Pesan commit memuat angka

## Catatan untuk reviewer

<!-- Hal yang kamu ragu, bagian yang ingin didiskusikan, atau yang sengaja kamu tinggalkan. -->
