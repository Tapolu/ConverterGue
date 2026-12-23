# ConverterGue

Konverter file yang jalan di komputer sendiri, tanpa upload dan tanpa akun. Masih tahap awal (v0.1.0, belum dirilis).

```sh
pnpm install
pnpm cli formats
pnpm cli convert foto.png --to jpeg --quality 85
pnpm cli convert data.json --to csv --json
```

Yang jalan sekarang: PNG, JPEG, WebP, BMP, serta JSON, CSV, dan TOML untuk pasangan tertentu.
App desktop baru menampilkan daftar format. Butuh Rust (via rustup), Node 26, pnpm, dan
[prasyarat Tauri 2](https://v2.tauri.app/start/prerequisites/).
