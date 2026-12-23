# Status

Terakhir diperbarui: 23 Desember 2026, akhir M3.

## Terverifikasi (macOS 27, Apple M6)

- 36 rute (`pnpm cli formats`): gambar, data, teks, arsip. Semua punya tes dengan file nyata.
- Arsip buatan `zip`, `ditto`, dan `tar` macOS bisa diekstrak; hasil kita bisa dibaca `unzip` dan `tar`.
- CSV 500.000 baris (22 MB): ke JSON 0,5 detik, ke YAML 2,2 detik, puncak RAM sekitar 1,1 GB.
- `.app` 9,5 MB, belum ditandatangani.
- App asli (M3): lima jenis file sekaligus, preset, riwayat, ganti bahasa dan tema.
- App asli (M2): konversi batch, file palsu, batal, coba ulang, dan keluar di tengah proses tanpa file sisa. Dijalankan
  dengan skrip di dalam app, jadi dialog pilih file/folder, drag & drop, dan "Buka lokasi" belum dicoba tangan.

## Keputusan owner

- Nama ConverterGue, lokal dulu tanpa push, macOS lalu Windows, CLI-first.
- Mulai dari M0-M1, FFmpeg menyusul, config boleh berubah.

## Belum diputuskan

- Lisensi final (usulan Apache-2.0), package ID final, cara build Windows.

## Batas yang diketahui

- Batal bekerja di antara operasi baca/tulis, jadi gambar yang sedang didekode bisa butuh waktu sejenak.
- Kalau proses dimatikan paksa (atau Ctrl+C di CLI), file `.convertergue-*` bisa tertinggal di folder tujuan.
- File data maksimum 64 MB dan harus UTF-8; gambar maksimum 32768 piksel per sisi dan 1 GB setelah dibuka.
- Key ganda di objek JSON: nilai terakhir yang dipakai, tanpa peringatan.
- CSV: sel yang bisa dibaca sebagai rumus hanya diberi peringatan, kecuali opsi CSV aman dinyalakan. Opsi itu
  mengubah isi sel (diberi awalan `'`).
- Arsip: symlink, hardlink, dan file khusus dilewati dengan catatan. Maksimum 100.000 entri, dan isi setelah dibuka
  200x ukuran arsip (minimal 1 GB, maksimal 50 GB). ZIP berpassword belum didukung.
- YAML: tag khusus, multi-dokumen, dan key ganda ditolak; komentar dan anchor hilang.
- HTML dari Markdown: HTML mentah jadi teks biasa dan script diblokir, tapi gambar dari internet tetap dimuat browser
  saat halamannya dibuka. HTML belum bisa jadi sumber konversi.
- Riwayat hanya mencatat pekerjaan dari app, bukan CLI. Bantuan (`--help`) CLI hanya bahasa Indonesia.
- Gambar animasi hanya diambil satu frame; metadata EXIF selalu dihapus.
- Setiap perubahan mengirim seluruh daftar ke UI. Belum diukur untuk daftar ribuan file.
- Saat nama hasil bentrok, app memakai nama baru ("foto (1).jpg"), sedangkan CLI gagal kecuali diberi `--rename`.
- Startup dan pemakaian RAM belum diukur. Windows, Linux, dan Intel Mac belum dites.
