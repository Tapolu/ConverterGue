# Status

Terakhir diperbarui: 23 Desember 2026, akhir M2.

## Terverifikasi (macOS 27, Apple M6)

- 16 rute konversi (`pnpm cli formats`): 12 gambar, 4 data. Semua dites dengan file nyata.
- `.app` 6,3 MB, belum ditandatangani.
- App asli: konversi batch, file palsu, batal, coba ulang, dan keluar di tengah proses tanpa file sisa. Dijalankan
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
- CSV dari JSON tidak menetralkan formula spreadsheet (`=`, `+`, `-`, `@`).
- Gambar animasi hanya diambil satu frame; metadata EXIF selalu dihapus.
- Setiap perubahan mengirim seluruh daftar ke UI. Belum diukur untuk daftar ribuan file.
- Saat nama hasil bentrok, app memakai nama baru ("foto (1).jpg"), sedangkan CLI gagal kecuali diberi `--rename`.
- Startup dan pemakaian RAM belum diukur. Windows, Linux, dan Intel Mac belum dites.
