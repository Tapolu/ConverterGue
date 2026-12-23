# Lisensi dependency

Pemeriksaan teknis, bukan pendapat hukum. Dari `cargo metadata` target macOS arm64, 23 Desember 2026:
hampir semua crate MIT dan/atau Apache-2.0. Yang perlu diperhatikan sebelum rilis:

- MPL-2.0 (5 crate): boleh dipakai, tapi source crate itu harus tetap tersedia bagi penerima binary.
- Unicode-3.0, BSD-3-Clause, Zlib: notice harus disertakan.
- SQLite (lewat `rusqlite`, ikut di binary) berstatus public domain.
- Tidak ditemukan GPL, LGPL, atau crate tanpa lisensi di target ini.

Belum dilakukan: audit paket npm, target Windows, `cargo deny`, dan THIRD_PARTY_NOTICES.
