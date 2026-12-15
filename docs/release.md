# Rilis dan pengiriman

Dokumen ini adalah daftar periksa terakhir sebelum repo dipakai orang lain.
Versi rilis mengikuti `Cargo.toml` (`[workspace.package].version`) dan
`CHANGELOG.md`. Tag memakai bentuk `vX.Y.Z`.

Rilis saat ini: **0.3.0** (2026-12-15). Versi 0.2.0 menambah biner
`jeumpa-serve` dan `jeumpa-agent`; 0.3.0 menambah server HTTP konkuren,
kunci API opsional, `POST /v1/decide`, loop pemilih tindakan berbasis
aturan, dan bukti latensi HTTP (`runs/029-http-latency/`).

## Apa yang dikirim

| Artefak | Isi |
|---|---|
| `jeumpa-core` | tensor, operasi numerik, RNG dan SHA-256 deterministik, Linear/MLP |
| `jeumpa-decide` | distribusi probabilitas, calibration, conformal, abstain, validator skema |
| `jeumpa-onnx` | pembaca artefak ONNX subset dan JSON |
| `jeumpa-serve` | satu biner: CLI `predict`/`decide` dan HTTP `/predict`, `/decision`, rute kompatibilitas |
| `jeumpa-agent` | kerangka agen: sandbox satu akar, unified diff, review, audit log berantai, loop pemilih tindakan berbasis aturan |
| `train/` | skrip Python untuk training dan evaluasi, bukan bagian produk |
| `runs/` | bukti setiap angka yang dikutip README |

Yang **tidak** dikirim dan tidak diklaim: model besar, LLM, WASM, TLS,
akun per pengguna, batas laju, dan eksekusi uang nyata.

## Sebelum tag

1. `./scripts/verify.sh` hijau (fmt, clippy `-D warnings`, semua tes; MSRV
   1.88 diperiksa bila toolchain-nya terpasang).
2. Tidak ada angka baru di README, CHANGELOG, atau `docs/criteria.md` tanpa
   berkas di `runs/<session>/`.
3. `cargo build --release -p jeumpa-serve -p jeumpa-agent` selesai tanpa
   peringatan.
4. Jalur keputusan tetap lulus `./scripts/decision-offline.sh`.
5. Versi di `Cargo.toml` dan judul teratas `CHANGELOG.md` sama.
6. `git status` bersih setelah commit rilis.

## Perintah rilis

```bash
cargo build --release -p jeumpa-serve -p jeumpa-agent
./scripts/verify.sh
git add -A
git commit -m "release: 0.3.0"
git tag -a v0.3.0 -m "jeumpa 0.3.0"
git push github v0.3.0
git push gitlab v0.3.0
git push codeberg v0.3.0
```

Jangan memakai `--force`. Bila satu host menolak karena non-fast-forward,
selesaikan riwayatnya lebih dulu; lihat `docs/mirrors.md`.

## Cara memakai setelah rilis

```bash
cargo build --release -p jeumpa-serve
./target/release/jeumpa-serve serve --bundle runs/002-wdbc-baseline --addr 127.0.0.1:8080
curl -s http://127.0.0.1:8080/health
```

Docker, systemd, dan daftar rute ada di `docs/deploy.md`. Pemakaian CLI dan
contoh perintah ada di `README.md` bagian "Use it now" dan "Ship it".

## Batas yang ikut dirilis

- Satu bundle contoh (WDBC, 62 parameter) pada satu host; angka latency dan
  RAM tidak berlaku untuk graph besar.
- Gate 4 (NCM) dan Gate 5 (time-series) terbuka. Jangan memasarkan fitur
  yang belum punya bukti.
- Gate 6 lulus dengan batas: beberapa koneksi bersamaan (satu utas per
  koneksi, tanpa batas jumlah), satu kunci API bersama yang opsional, tanpa
  TLS/batas laju/akun per pengguna.
- Gate 7 adalah kerangka: sandbox membatasi pustaka agen, bukan kernel;
  review hanya nama; loop pemilih tindakan berbasis aturan, bukan model
  terlatih.
- Angka OOD berasal dari kohort eksternal dengan modalitas sama dan masih
  melewatkan lebih dari 85% kasus.

## Rollback

Rilis tidak mengubah bobot model saat inference. Kembalikan versi dengan
checkout tag sebelumnya, lalu jalankan ulang `./scripts/verify.sh`:

```bash
git checkout v0.2.0
```

`jeumpa-serve --data` menyimpan checkpoint dataset dan model; `restore`
memakai checkpoint terbaru yang checksum-nya cocok (`src/learn.rs`).
