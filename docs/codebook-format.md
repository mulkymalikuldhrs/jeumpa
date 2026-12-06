# Format kanonik codebook — `jeumpa-residual-codebook` v1

Dokumen ini adalah kontrak untuk berkas `codebook.vq`: satu-satunya bentuk
codebook residual-VQ yang disimpan dan dimuat ulang. Penulisnya
`ResidualVq::to_text` (Rust) dan `canonical_text` (`train/codebook.py`);
pembacanya `ResidualVq::from_text`. Kedua sisi menulis byte yang sama untuk
codebook yang sama — dibuktikan di `runs/012-codebook-reconstruction/`.

Tujuannya sempit dan harus tetap sempit: **tokenizer yang disimpan hari ini
menghasilkan kode yang sama setelah dimuat di mesin lain.** Format ini tidak
memuat metadata training, split, atau preprocessing; itu urusan
`codebook.json`.

## Nilai disimpan sebagai bit, bukan angka desimal

Setiap nilai `f32` ditulis sebagai 8 digit heksadesimal huruf kecil dari
`value.to_bits()`. Alasannya bukan estetika:

- konversi desimal→`f32` bisa membulatkan ke nilai tetangga, dan pada jarak
  yang hampir kembar pembulatan sekecil itu membalik pemenang `nearest`,
  sehingga tokenizer yang "sama" menghasilkan kode berbeda;
- `-0.0` dan `0.0` punya bit berbeda dan tidak boleh saling menggantikan;
- penulisan bit tidak bergantung pada locale, versi bahasa, atau mode
  pembulatan pustaka `printf`/`strtod`.

Karena itu tidak ada angka desimal di dalam berkas selain header hitungan
(`dim`, `levels`, `entries`) dan checksum.

## Tata bahasa

Berkas adalah ASCII. Token dipisahkan oleh whitespace ASCII (spasi, tab, CR,
LF), sehingga CRLF dan baris kosong tidak mengubah arti. Urutannya tetap:

```text
jeumpa-residual-codebook 1
dim <d>
levels <l>
level 0 entries <e0>
<8 hex digit> x (d * e0)
level 1 entries <e1>
<8 hex digit> x (d * e1)
...
level <l-1> entries <e(l-1)>
<8 hex digit> x (d * e(l-1))
checksum <16 hex digit>
```

Aturan penulisan (dan yang diterima pembaca):

- `<d>`, `<l>`, `<e>` adalah bilangan desimal tanpa tanda, tanpa titik, dan
  tanpa nol di depan (`0` hanya muncul sebagai angka nol itu sendiri).
- Indeks level harus muncul berurutan mulai `0` sampai `levels - 1`; indeks
  yang melompat atau berulang ditolak.
- Setiap entri adalah `d` token; satu entri per baris saat ditulis, tetapi
  pembaca hanya melihat token, jadi pemenggalan baris tidak mengikat.
- `d >= 1`, `l >= 1`, setiap level `entries >= 1`. Pelanggaran bentuk ini
  ditolak oleh `ResidualVq::new`, bukan diterima sebagai codebook kosong.
- Nilai harus finite; bit NaN atau tak hingga ditolak.
- Tidak boleh ada token setelah checksum.

## Checksum

`checksum` adalah FNV-1a 64 (offset basis `0xcbf29ce484222325`, prime
`0x100000001b3`) atas payload yang sama dengan yang di-SHA-256 menjadi
`codebook_sha256` di `codebook.json`:

```text
payload = bits_f32_le(codebooks[0][0][0]) .. bits_f32_le(codebooks[l-1][e-1][d-1])
```

Urutannya level → entri → dimensi, little-endian, tanpa padding. Jadi
`checksum` dan `codebook_sha256` menamai isi yang sama dengan dua fungsi
berbeda: yang pertama untuk mendeteksi berkas rusak saat dimuat tanpa
menambah dependensi, yang kedua untuk mencatat identitas artefak.

Berkas yang berubah satu bit akan menghasilkan checksum berbeda dan ditolak
(`CodecError::ChecksumMismatch`); tidak ada pembacaan sebagian atau
"perbaikan" diam-diam.

## Contoh

Codebook 2 dimensi, 1 level, 2 entri: `[[0.0, -0.0], [1.0, -2.5]]`.

```text
jeumpa-residual-codebook 1
dim 2
levels 1
level 0 entries 2
00000000 80000000
3f800000 c0200000
checksum f55720385e4fdc98
```

Bit `0.0 = 0x00000000`, `-0.0 = 0x80000000`, `1.0 = 0x3f800000`,
`-2.5 = 0xc0200000`. Contoh ini dikunci sebagai tes
(`writer_emits_the_pinned_text`) agar perubahan header, padding, atau
huruf besar/kecil langsung gagal.

## Dipakai di mana

| Berkas | Penulis | Isi |
|---|---|---|
| `codebook.vq` | `train/codebook.py` | codebook kanonik, satu-satunya masukan `from_text` |
| `train_codes.txt` | `train/codebook.py` | kode tiap baris `train_features.txt`, satu baris per baris |
| `serialization.json` | `examples/codebook_reload.rs` | hash berkas, hash tulisan ulang, hash kode hasil muat ulang |
| `parity.json` | `train/codebook.py --parity` | perbandingan kedua hash di atas dengan artefak Python |

Memuat di Rust:

```rust
let text = std::fs::read_to_string("codebook.vq")?;
let tokenizer = jeumpa_ncm::ResidualVq::from_text(&text)?;
let codes = tokenizer.encode(&features)?;
```

Menulis di Python (dari `train/codebook.py`):

```python
path.write_bytes(canonical_text(codebooks).encode("ascii"))
```

## Jaminan dan batas

Yang dijamin format ini:

- bit `f32` yang sama setelah simpan→muat, di mesin dan arsitektur mana pun
  yang memakai IEEE-754 32-bit (semua target Rust yang didukung);
- berkas yang rusak, terpotong, atau berasal dari versi format lain ditolak
  dengan kesalahan yang menyebut tokennya;
- teks yang ditulis ulang dari tokenizer hasil muat identik byte demi byte.

Yang **tidak** dijamin oleh format ini:

- hasil training yang sama di mesin lain — itu urusan `train_codebooks`, dan
  di luar codebook ini tidak ada RNG atau jam di jalur encode;
- kompatibilitas mundur otomatis: versi selain `1` ditolak, bukan ditebak;
- metadata training, split, atau preprocessing — semuanya tetap di
  `codebook.json` dan tidak ikut ke dalam tokenizer;
- kompresi: berkas ini lebih besar daripada biner mentah karena setiap nilai
  memakai 9 byte teks. Ukurannya kecil untuk codebook 3 × 16 × 30
  (sekitar 15 KB) dan bukan target optimasi.
