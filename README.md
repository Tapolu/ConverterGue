# ConverterGue

Konverter file yang jalan di komputer sendiri, tanpa upload dan tanpa akun. Masih tahap awal (v0.1.0).

**Unduh:** [Releases](https://github.com/Tapolu/ConverterGue/releases) untuk macOS (Apple Silicon) dan Windows
(belum dicoba). Cara pasang ada di [docs/INSTALL.md](docs/INSTALL.md). Android belum tersedia.

## Dari source

```sh
pnpm install
pnpm cli formats
pnpm cli convert foto.png --to jpeg --quality 85
pnpm cli convert foto.png --to png --width 1600
pnpm cli convert data.json --to csv --json
pnpm cli pack catatan.md folder --to zip --name paket
pnpm cli extract paket.zip
```

Yang jalan sekarang: gambar (PNG, JPEG, WebP, BMP; HEIC sebagai sumber, di macOS saja), PDF (dari gambar, TXT,
dan Markdown; ke PNG, JPG, TXT), data (JSON, CSV, YAML, TOML), teks (Markdown, TXT ke HTML),
dan arsip (ZIP, TAR, TAR.GZ, GZ). Audio dan video butuh FFmpeg yang dipasang sendiri; aktifkan dengan
`pnpm cli engine use` atau di Pengaturan. Daftar pasangannya ada di `pnpm cli formats`.
App desktop: `pnpm app`. Butuh Rust (via rustup), Node 26, pnpm, dan
[prasyarat Tauri 2](https://v2.tauri.app/start/prerequisites/).

Dokumen: [panduan](docs/PANDUAN.md), [installer](docs/INSTALL.md), [QC](docs/QC.md), [status](docs/STATUS.md),
[draf rilis](docs/rilis/v0.1.0-draft.md). Draf website ada di `website/`.

Lisensi [Apache-2.0](LICENSE). Komponen pihak ketiga ada di [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
