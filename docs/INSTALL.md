# Instalasi

Unduh file dari halaman [Releases](https://github.com/Tapolu/ConverterGue/releases).

| Sistem | File | Status |
| --- | --- | --- |
| macOS 13.3 ke atas, Apple Silicon (M1 dan setelahnya) | `ConverterGue_0.1.0_aarch64.dmg` | diuji |
| Windows 10/11 64-bit | `ConverterGue_0.1.0_x64-setup.exe` | dibangun otomatis, **belum dicoba di Windows** |
| Mac Intel, Linux | belum ada | |
| Android, iOS | belum ada | app ini baru untuk desktop |

Kedua installer belum ditandatangani dengan sertifikat berbayar, jadi sistem akan memperingatkan saat pertama dibuka.

## macOS

1. Buka file `.dmg`, lalu tarik **ConverterGue** ke folder **Applications**.
2. Buka ConverterGue. macOS akan menolaknya karena belum dinotarisasi.
3. Buka **System Settings → Privacy & Security**, gulir ke bawah, klik **Open Anyway**, lalu buka lagi.

## Windows

1. Jalankan file `-setup.exe`.
2. Kalau muncul **Windows protected your PC**, klik **More info → Run anyway**.
3. Ikuti installer. App dipasang untuk pengguna saat ini, tanpa hak administrator. Kalau WebView2 belum ada,
   installer mengunduhnya, jadi butuh internet sekali.

## Audio dan video (opsional)

Butuh FFmpeg yang dipasang sendiri. Gambar, data, teks, dan arsip jalan tanpa ini.

macOS, dengan [Homebrew](https://brew.sh):

```sh
brew install ffmpeg
```

Windows, di PowerShell:

```sh
winget install Gyan.FFmpeg
```

Lalu buka **Pengaturan → Audio dan video**, klik **Cek lagi** atau **Pilih file FFmpeg**.

## Memeriksa file unduhan

Bandingkan hasilnya dengan `SHA256SUMS.txt` di halaman Releases.

```sh
shasum -a 256 ConverterGue_0.1.0_aarch64.dmg
```

Di Windows: `certutil -hashfile ConverterGue_0.1.0_x64-setup.exe SHA256`

## Membangun dari source

Butuh Rust (via rustup), Node 26, pnpm, dan [prasyarat Tauri 2](https://v2.tauri.app/start/prerequisites/).

```sh
pnpm install
pnpm app:build
```

Hasilnya di `target/release/bundle/`. Workflow `.github/workflows/installer.yml` membangun versi macOS dan Windows
kalau dipicu manual.
