# Installer

## Membangun

`pnpm app:build` menghasilkan installer untuk sistem yang sedang dipakai di `target/release/bundle/`:
`.app` dan `.dmg` di macOS, installer NSIS `.exe` di Windows.

Workflow `.github/workflows/installer.yml` membangun keduanya kalau dipicu manual. **Belum pernah dijalankan**,
karena repository ini belum punya remote.

## Memasang di macOS (13.3 ke atas, Apple Silicon)

App ditandatangani ad-hoc, tanpa sertifikat Apple dan tanpa notarisasi. Di Mac lain, hasil unduhan akan
ditolak saat pertama dibuka. Buka **System Settings → Privacy & Security**, lalu pilih **Open Anyway**.
Menghilangkan langkah ini butuh Apple Developer Program (berbayar).

Versi minimum 13.3 mengikuti kebutuhan Tailwind CSS 4; belum dicoba di macOS lama.

## Windows

Konfigurasi installer sudah ada (`tauri.windows.conf.json`), tapi belum pernah dibangun atau dites.
Installer yang belum ditandatangani akan diperingatkan SmartScreen. Installer mengunduh WebView2 kalau belum ada.
