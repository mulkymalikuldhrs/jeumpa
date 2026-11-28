# Keamanan

## Yang dilindungi

Token akses, model hasil latihan, log keputusan, dan — kalau kelak ada —
uang.

## Aturan

- Kredensial hanya di Secrets: Kaggle Secrets atau Secrets aplikasi.
  Tidak di kode, notebook, commit, log, atau chat.
- `.gitignore` wajib memuat `data/`, `*.safetensors`, `*.onnx`, `*.pt`,
  `.env*`, dan `kaggle.json`.
- Kode agen berjalan di sandbox, tanpa jaringan keluar kecuali endpoint
  yang didaftarkan tegas.
- Setiap perubahan oleh agen berupa diff yang harus direview.
- Tidak ada eksekusi transaksi tanpa konfirmasi manusia.

## Kemungkinan ancaman

| Ancaman | Akibatnya | Penjaganya |
|---|---|---|
| Token tercetak di log | akun disalahgunakan | jangan pernah menulis token ke stdout |
| Instruksi menyusup lewat data | keputusan salah | data tidak pernah dianggap perintah |
| Agen merusak repo | pekerjaan hilang | sandbox, diff review, commit per gate |
| Kebocoran data di backtest | uang hilang | tes otomatis |
| Model mengubah diri sendiri | memburuk diam-diam | hanya head, shadow, rollback |

## Kalau ragu

Berhenti. Tulis pertanyaannya di `runs/` sebagai catatan terbuka. Jangan
menebak pada hal yang menyangkut uang atau kredensial.
