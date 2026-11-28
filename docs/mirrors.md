# Cermin repo (mirror)

Jeumpa disimpan di tiga tempat sekaligus. Isinya sama; yang berbeda hanya
nama akun di tiap layanan.

| Layanan  | Alamat                                        | Akun                | Visibilitas |
|----------|-----------------------------------------------|---------------------|-------------|
| GitHub   | `github.com/mulkymalikuldhrs/jeumpa`           | `mulkymalikuldhrs`  | privat      |
| GitLab   | `gitlab.com/mulkymalikuldhr/jeumpa`            | `mulkymalikuldhr`   | privat      |
| Codeberg | `codeberg.org/mulkymalikuldhr/jeumpa`          | `mulkymalikuldhr`   | privat      |

Catatan penting: akun GitHub memakai huruf **s** di belakangnya, dua
layanan lain tidak. Salah ketik di sini akan menghasilkan 404, bukan
galat yang jelas.

## Kenapa tiga tempat

Kalau satu layanan berubah aturan — harga, wilayah, kebijakan — repo
tidak ikut hilang. Sejarah commit yang sama ada di tiga tempat, dan
siapa pun bisa memeriksa bahwa isinya identik.

## Cara menyinkronkan

Jangan tempel token ke URL remote, ke berkas, atau ke pesan commit.
Token dibaca dari environment dan dibuang bersama proses yang selesai.

```bash
export GH_TOKEN=...   # github.com
export GL_TOKEN=...   # gitlab.com
export CB_TOKEN=...   # codeberg.org
./scripts/sync-remotes.sh main
```

Skrip itu membuat askpass sementara di direktori `mktemp`, mendorong
`main` ke ketiga cermin, lalu menghapus direktori tersebut saat keluar.

Tanpa skrip, satu cermin bisa didorong sendiri:

```bash
git push origin  HEAD:refs/heads/main   # GitLab
git push codeberg HEAD:refs/heads/main  # Codeberg
git push github  HEAD:refs/heads/main   # GitHub
```

## Memeriksa bahwa ketiganya sama

```bash
git ls-remote origin  refs/heads/main
git ls-remote codeberg refs/heads/main
git ls-remote github  refs/heads/main
```

Tiga baris itu harus menampilkan hash yang sama. Kalau berbeda, berarti
ada commit yang belum terdorong — bukan berarti isinya rusak.

## Token

Token hanya hidup di Secrets milik masing-masing layanan atau di
environment sesi. Token tidak pernah masuk ke repo, ke `git remote -v`
dalam bentuk berisi token, ke log, atau ke percakapan. Aturan ini sama
dengan bagian 5 `AGENTS.md`.

Kalau token bocor: cabut di layanan asalnya lebih dulu, baru buat yang
baru. Mengganti token tanpa mencabut yang lama tidak menyelesaikan apa
pun.
