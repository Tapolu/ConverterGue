# Status

Terakhir diperbarui: 23 Desember 2026, akhir M1.

## Terverifikasi (macOS 27, Apple M6)

- 16 rute konversi (`pnpm cli formats`): 12 gambar, 4 data. Semua dites dengan file nyata.
- `.app` 4,8 MB, `.dmg` 1,9 MB, belum ditandatangani.
- Isi halaman app (16 rute lewat IPC) dibaca langsung dari WebView. Tampilan visualnya belum dilihat mata.

## Keputusan owner

- Nama ConverterGue, lokal dulu tanpa push, macOS lalu Windows, CLI-first.
- Mulai dari M0-M1, FFmpeg menyusul, config boleh berubah.

## Belum diputuskan

- Lisensi final (usulan Apache-2.0), package ID final, cara build Windows.

## Batas yang diketahui

- Belum ada cancel. Kalau proses dimatikan paksa, file `.convertergue-*` bisa tertinggal di folder tujuan.
- File data maksimum 64 MB dan harus UTF-8; gambar maksimum 32768 piksel per sisi dan 1 GB setelah dibuka.
- Key ganda di objek JSON: nilai terakhir yang dipakai, tanpa peringatan.
- CSV dari JSON tidak menetralkan formula spreadsheet (`=`, `+`, `-`, `@`).
- Gambar animasi hanya diambil satu frame; metadata EXIF selalu dihapus.
- Tipe IPC di `apps/client/src/ipc.ts` masih ditulis tangan; dibuat otomatis di M2.
- Startup dan pemakaian RAM belum diukur. Windows, Linux, dan Intel Mac belum dites.
