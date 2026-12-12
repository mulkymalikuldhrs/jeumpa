# 022 — Jalur keputusan tanpa jaringan

Tanggal: 12 Desember 2026.
Harness: `./scripts/decision-offline.sh`.
Bukti mentah: `metrics.json`, `decide-output.json`, `decide-stderr.txt`.

## Yang dikerjakan

CLI `jeumpa-serve decide` dijalankan di dalam ruang nama jaringan kosong
(`unshare -rn`, tanpa antarmuka jaringan). Tujuannya satu: membuktikan
bahwa jalur keputusan tidak butuh jaringan, bukan hanya "kelihatannya
offline" dari kode.

```bash
unshare -rn ./target/release/jeumpa-serve decide \
  --bundle runs/002-wdbc-baseline --json "<baris 2 data/wdbc/wdbc.csv>"
```

## Hasil

| Hal | Nilai |
| --- | --- |
| Isolasi | `unshare -rn`, ruang nama jaringan tanpa antarmuka |
| Kode keluar | 0 |
| Keluaran | `decide-output.json`, diperiksa terhadap `schemas/decision.schema.json` oleh CLI sebelum dicetak |
| SHA-256 keluaran | `4e8af818ad70b52c6fa8cf62f21af76315b2f85481bcd7884615c514ad19de86` |
| Host | 4 core, 8 388 608 kB RAM |

Perintah yang sama juga berjalan tanpa isolasi dengan hasil yang sama, jadi
isolasi tidak mengubah angka atau bentuk keluaran.

## Batas

- Satu bundle (`runs/002-wdbc-baseline`) dan satu baris. Ini bukti untuk
  jalur CLI, bukan untuk setiap jalur yang mungkin ditambahkan nanti.
- Rute HTTP tidak dijalankan di dalam ruang nama, karena loopback mati di
  sana. `POST /decision` diuji di `crates/jeumpa-serve/tests/http.rs`.
- Tidak ada angka latensi di sini; latensi ada di `runs/021-cli-latency/`.
