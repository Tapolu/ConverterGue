# Lisensi dependency

Pemeriksaan teknis, bukan pendapat hukum. Dari `cargo metadata` target macOS arm64 dan Windows x64,
24 Desember 2026: hampir semua crate MIT dan/atau Apache-2.0. Yang perlu diperhatikan sebelum rilis:

- MPL-2.0 (5 crate): boleh dipakai, tapi source crate itu harus tetap tersedia bagi penerima binary.
- Unicode-3.0, BSD-3-Clause, Zlib: notice harus disertakan.
- `base64` (MIT atau Apache-2.0) dipakai langsung oleh core untuk gambar latar.
- SQLite (lewat `rusqlite`, ikut di binary) berstatus public domain.
- Tidak ditemukan GPL, LGPL, atau crate tanpa lisensi di kedua target.
- Windows saja: WebView2 Loader (BSD-3-Clause, Microsoft) ikut di binary. Installer dibuat NSIS (zlib/libpng);
  modul LZMA-nya CPL 1.0 dengan pengecualian linking. Keduanya dicatat di bagian "Khusus Windows".

FFmpeg tidak dibagikan bersama app; pengguna memakai miliknya sendiri. Hasil audit dan alasannya ada di
[ADR 0004](adr/0004-ffmpeg-milik-pengguna.md).

| Build FFmpeg | Lisensi | Boleh dibundel? |
|---|---|---|
| Homebrew 9.1 (x264, x265, version3) | GPL-3.0-or-later | tidak, kecuali memenuhi kewajiban GPL |
| Build sendiri tanpa komponen GPL | LGPL-2.1-or-later | mungkin, dengan notice dan source; paten codec perlu ditinjau |
| Build dengan `--enable-nonfree` | tidak bisa dibagikan | tidak |

ConverterGue sendiri berlisensi Apache-2.0 (`LICENSE`). `pnpm notices` membuat ulang
[THIRD_PARTY_NOTICES.md](../THIRD_PARTY_NOTICES.md) dari dependency yang ikut di binary macOS arm64 dan Windows x64,
termasuk paket npm yang ikut di tampilan. Jalankan lagi setiap dependency berubah. Kedua file ikut di dalam `.app`
(`Contents/Resources`) dan installer Windows.

Belum dilakukan: target Intel dan Linux, serta `cargo deny`.
