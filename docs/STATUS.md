# Status

Terakhir diperbarui: 24 Desember 2026, setelah HEIC. Draft release v0.1.0 dibuat sebelum PDF dan HEIC.

## Rilis

- Repo publik: https://github.com/Tapolu/ConverterGue.
- Draft release `v0.1.0` dibuat dari commit `bfe1e57`: `.dmg`, `.exe`, dan `SHA256SUMS.txt`. Belum dipublikasikan,
  belum ada tag.
- Workflow `installer` hijau di macOS dan Windows, termasuk tes (tes audio/video dilewati).
- `.dmg` dari build itu: utuh, tanda tangan ad-hoc valid, lisensi ikut di dalamnya. Belum dipasang dan dicoba tangan.
- `.exe` belum pernah dipasang atau dijalankan di Windows.

## Android

`.apk` debug mengonversi gambar, data, teks, GZ, dan arsip gabungan di emulator; di HP asli baru dicoba sebentar. Rincian dan
batasannya di [ANDROID.md](ANDROID.md).

## Terverifikasi (macOS 27, Apple M6)

- 91 rute di macOS (`pnpm cli formats`): 51 bawaan, dan 40 audio/video yang butuh FFmpeg. Semua punya tes dengan file nyata.
- PDF ([ADR 0006](adr/0006-engine-pdf-rust-murni.md)): diuji lewat CLI dan core dengan PDF buatan macOS dan buatan sendiri.
  Opsi PDF di GUI lolos tes komponen, belum dicoba di app asli. Di emulator Android dicoba PDF ke TXT dan
  PNG ke PDF; PDF ke gambar disembunyikan di sana.
- Review 25 Desember 2026 (Rust, React, keamanan, kegagalan diam-diam) atas HEIC dan Android: temuannya diperbaiki,
  kecuali batas memori PDF di Android.
- HEIC ([ADR 0007](adr/0007-heic-lewat-macos.md)): diuji lewat core dan CLI dengan HEIC buatan `sips`, termasuk foto
  diputar. Belum dicoba dengan foto asli dari iPhone.
- FFmpeg yang diuji hanya Homebrew 9.1.
- Arsip buatan `zip`, `ditto`, dan `tar` macOS bisa diekstrak; hasil kita bisa dibaca `unzip` dan `tar`.
- CSV 500.000 baris (22 MB): ke JSON 0,5 detik, ke YAML 2,2 detik, puncak RAM sekitar 1,1 GB.
- Dengan PDF, `.app` 18 MB dan `.dmg` 8,5 MB (sebelumnya 9,6 dan 4,3 MB; angka di PERFORMA.md dari sebelum PDF).
  Bertanda tangan ad-hoc, belum dinotarisasi. Rincian di
  [PERFORMA.md](PERFORMA.md), cara pasang di [INSTALL.md](INSTALL.md).
- App bertanda tangan (M5): konversi termasuk FFmpeg jalan, dan daftar 10.000 file selesai.
- Tampilan bisa diatur: 10 template warna lembut, 4 pola latar, atau gambar sendiri, panel 50% tembus. Ukuran ikut jendela. Ada panduan awal untuk FFmpeg dan
  penjelasan per kode error. Di app asli, panduan, template, dan pola jalan. Kemungkinan gagal ada di `QC.md`. Tombol "Pakai gambar sendiri" (dialog) belum
  dicoba tangan.
- Desain UI baru: tata letak, progres, dan hasil diukur lewat skrip di app asli. Tampilannya dilihat di browser
  (terang, gelap, dan jendela terkecil); jendela app asli belum bisa difoto, jadi perlu dilihat owner.
- App asli (M4): mengaktifkan FFmpeg, konversi MOV dan FLAC, progres, dan keluar di tengah konversi tanpa file atau
  proses sisa. Tombol "Pilih file FFmpeg" belum dicoba tangan.
- App asli (M3): lima jenis file sekaligus, preset, riwayat, ganti bahasa dan tema.
- App asli (M2): konversi batch, file palsu, batal, coba ulang, dan keluar di tengah proses tanpa file sisa. Dijalankan
  dengan skrip di dalam app, jadi dialog pilih file/folder, drag & drop, dan "Buka lokasi" belum dicoba tangan.

## Keputusan owner

- Lisensi Apache-2.0.
- Nama ConverterGue, macOS lalu Windows, CLI-first. Repo sudah publik di GitHub.
- Mulai dari M0-M1, FFmpeg menyusul, config boleh berubah.

## Belum diputuskan

- Apakah FFmpeg dibundel (butuh build LGPL sendiri dan tinjauan paten codec).
- Package ID final.

## Batas yang diketahui

- PDF: maksimum 256 MB; 500 halaman ke gambar, 2000 ke teks; 40 juta piksel per halaman. Berpassword ditolak, hasil
  scan tidak bisa jadi teks. PDF dibaca di proses anak dengan batas memori 2 GB; proses itu dimatikan kalau 120 detik
  tanpa satu halaman pun selesai. Diuji di macOS dengan gambar raksasa, aliran yang mengembang 4 GB, dan form
  berantai. Android mengerjakannya di proses app sendiri, jadi di sana batas itu tidak ada. Sebagian isi halaman yang
  rusak bisa hilang tanpa terdeteksi. Saat proses anak kehabisan memori, macOS mencatat laporan crash untuk
  `convertergue-desktop`; apakah muncul dialog "quit unexpectedly" belum dilihat.
- PDF ke teks tidak memulihkan tabel atau kolom. TXT/Markdown ke PDF memakai satu font (Latin, Yunani, Sirilik);
  huruf lain ditolak. Sumber teksnya maksimum 10 MB.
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
- Kalau app atau CLI dimatikan paksa saat konversi media, FFmpeg tetap jalan sampai filenya selesai.
- Video: hanya trek suara pertama yang ikut; subtitle, chapter, dan gambar sampul tidak ikut. HDR jadi SDR tanpa
  penyesuaian warna. Semua itu diberi catatan, kecuali chapter.
- H.264 lewat VideoToolbox (dipakai kalau FFmpeg tidak punya x264) sudah dicoba tangan, tapi belum ada tes otomatisnya.
- Riwayat hanya mencatat pekerjaan dari app, bukan CLI. Bantuan (`--help`) CLI hanya bahasa Indonesia.
- Gambar animasi hanya diambil satu frame; metadata EXIF selalu dihapus.
- Di daftar sekitar 10.000 file, UI masih tersendat sampai 2 detik.
- App Windows belum dicoba tangan, dan konversi audio/video belum dites di Windows.
- Saat nama hasil bentrok, app memakai nama baru ("foto (1).jpg"), sedangkan CLI gagal kecuali diberi `--rename`.
- Windows, Linux, dan Intel Mac belum dites.
