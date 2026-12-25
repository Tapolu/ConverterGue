# ADR 0007: HEIC dibuka dengan `sips` bawaan macOS

Status: diterima untuk M7+, 24 Desember 2026.

HEIC memakai codec HEVC yang dilindungi paten, dan pustaka Rust murni untuk itu masih sangat muda (atau AGPL). macOS
sudah punya dekoder resmi di `/usr/bin/sips`, jadi app memakainya: tanpa dependency, tanpa unduhan, tanpa membundel
codec.

- HEIC hanya sumber, dengan tujuan JPG, PNG, WebP, BMP, dan PDF. Rutenya hanya ada di build macOS. Windows dan Android
  belum ditawari tujuan.
- Path `sips` tetap (bukan dari PATH), tanpa shell, dengan path input mutlak. Proses dimatikan saat dibatalkan atau
  setelah 120 detik.
- Ukuran dibaca dari header dulu (`sips -g`); di atas batas gambar biasa ditolak sebelum didekode.
- Hasil dekode ditulis ke folder sementara pribadi, lalu lewat jalur gambar biasa (hapus metadata, verifikasi). Jalur
  PDF memakai JPEG kualitas 90 dari `sips`, atau PNG kalau fotonya transparan.
- Hanya foto utama. HDR, Live Photo, dan metadata tidak ikut; ini tertulis di catatan tiap rute.
- AVIF memakai wadah yang sama dan tetap ditolak.

Ditolak untuk sekarang: FFmpeg milik pengguna (jalan di Windows, tapi HEIC jadi butuh pasang program) dan crate Rust
murni (belum matang, dan urusan paten pindah ke app ini). Tinjau lagi saat Windows atau Android butuh HEIC.
