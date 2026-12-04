# Run 006 — replay lintas proses, latency, peak RAM, uji offline

Tanggal: 2026-12-04 · Fase 3 · Status: **Gate 3 lulus pada host ini,
dengan batas yang dinyatakan**.

## Lingkup

Run 003 dan 005 membuktikan parity Python↔Rust untuk dua keluarga model.
Run ini menutup tiga syarat Gate 3 yang tersisa:

1. replay fixture yang sama menghasilkan output identik lintas proses,
   dengan hash model, konfigurasi, dan input dicatat;
2. latency CPU dan peak RAM diukur, bukan diklaim;
3. jalur inference berjalan tanpa network access.

## Metode

`./scripts/gate3.sh` menjalankan `crates/jeumpa-onnx/examples/gate3.rs`:

- **Replay** — dua proses terpisah menjalankan graph yang sama pada
  fixture yang sama. Tiap proses menulis hash `model.json`, `model.onnx`,
  `training.config_sha256`, `fixture.json`, dan digest bit-exact output
  (`f32::to_bits` per nilai). Proses ketiga membandingkan keduanya dan
  menolak bila PID-nya sama.
- **Latency** — proses terpisah, warmup 20 iterasi, lalu 300 iterasi
  batch 57 baris dan 300 iterasi satu baris; p50/p95/min/maks dilaporkan.
- **Peak RAM** — `VmHWM` dari `/proc/self/status` di proses pengukuran.
- **Offline** — replay yang sama dijalankan di dalam `unshare -rn`
  (user + network namespace tanpa route). Sebelum itu `net-probe`
  memastikan koneksi TCP keluar memang gagal di namespace tersebut.

## Hasil terukur

### Replay lintas proses

| Kasus | PID | Output SHA256 |
|---|---|---|
| linear | 8524 vs 8525 | `6e1f0928328356dc4896b807ca4b0f292c9dbf9792164021f8e4d404726cb4a9` |
| MLP | 8527 vs 8528 | `e729b850d7d20e17d654acc715f061715aa5d7ef8a39595135c6573ac1a28e3f` |

Hash yang sama di kedua proses untuk linear:
`model.json` `72b26fc9…630d308`, `model.onnx` `eb9ef432…4a266d8d`,
config `cdeb9c53…6c5791`, fixture `67a3d2b7…6924ba0`.
MLP: `model.json` `d537dc4c…6ee51519`, `model.onnx` `ed76b2f2…292e03245`,
config dan fixture sama. Tidak ada perbedaan satu bit pun.

### Latency CPU (batch 57 baris / satu baris)

| Kasus | p50 batch | p95 batch | p50 satu baris | p95 satu baris |
|---|---:|---:|---:|---:|
| linear (62 parameter) | 0,0089 ms | 0,0102 ms | 0,00115 ms | 0,00123 ms |
| MLP (530 parameter) | 0,0470 ms | 0,0546 ms | 0,00283 ms | 0,00296 ms |

Target jalur cepat: **< 500 ms**; terukur lebih dari empat orde di bawahnya.

### Peak RAM

| Kasus | VmHWM |
|---|---:|
| linear | 5.188 KB |
| MLP | 4.796 KB |
| proses replay | 5.484 KB |

Target: **< 1,5 GB**; terukur sekitar 5 MB, termasuk binary dan data.

### Offline

- `unshare -rn true` berhasil; `net-probe` di dalam namespace gagal
  menghubungi `1.1.1.1:80` dengan `Network is unreachable (os error 101)`.
- Replay linear dan MLP di dalam namespace menghasilkan hash output yang
  identik dengan run online (dibandingkan dengan `verify`).
- Catatan: ini membuktikan jalur inference berjalan tanpa route jaringan,
  bukan kebijakan firewall untuk seluruh sistem.

## Lingkungan pengukuran

| Item | Nilai |
|---|---|
| CPU | `unknown` (VM, `/proc/cpuinfo` tidak mengekspos model) |
| Core tersedia | 2 |
| RAM total | 4.194.304 kB (4 GiB) |
| OS | Linux |
| Profil build | `--release` |

Target di AGENTS.md menyebut CPU 8 GB sebagai perangkat acuan; host ini
2 vCPU / 4 GiB. Karena hasilnya jauh di bawah ambang, perbedaan host
tidak mengubah kesimpulan untuk graph sekecil ini, tetapi angka ini
**bukan** benchmark perangkat acuan dan tidak boleh dipakai untuk model
besar.

## Artefak

- `metrics.json` — ringkasan status Gate 3, hash, latency, RSS, offline.
- `linear-replay-a.json`, `linear-replay-b.json`, `linear-replay-offline.json`.
- `mlp-replay-a.json`, `mlp-replay-b.json`, `mlp-replay-offline.json`.
- `linear-bench.json`, `mlp-bench.json` — termasuk lingkungan dan target.
- `offline.json` — metode namespace, hasil probe, dan kesamaan output.

## Cara mereproduksi

```bash
./scripts/gate3.sh
```

Skrip keluar dengan kode bukan nol bila replay berbeda, salah satu
ambang terlampaui, atau output offline tidak identik.

## Batas

- Replay membandingkan dua proses pada binary dan mesin yang sama; lintas
  arsitektur atau versi compiler belum diuji.
- Peak RSS adalah seluruh proses pengukuran, bukan hanya alokasi graph.
- Graph-nya kecil (57×30, 62 dan 530 parameter), jadi latency dan RSS
  yang rendah tidak membuktikan perilaku model besar.
- Gate 3 lulus untuk artefak dan jalur inference ini; ia tidak mengklaim
  kualitas probabilitas (itu milik Run 002) atau dukungan ONNX umum.
