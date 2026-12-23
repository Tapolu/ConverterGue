# QC: kemungkinan gagal

Terakhir dijalankan 23 Desember 2026. Hanya macOS di Apple Silicon yang benar-benar diuji. Windows, Linux, dan
Intel Mac hanya ditinjau dari kode dan konfigurasi.

## Diuji di macOS (CLI, memakai core yang sama dengan app)

| Keadaan | Hasil | Penyebab / tindakan |
| --- | --- | --- |
| Drive tujuan exFAT (flashdisk, SSD eksternal) | Dulu gagal `Operation not supported (os error 45)`, sekarang jalan | exFAT tidak bisa rename tanpa menimpa; namanya kini dipesan dulu. Diuji di disk image. |
| Drive tujuan FAT32 | Jalan | |
| Drive penuh | Gagal, tidak meninggalkan file sementara | `No space left on device` |
| Folder tujuan hanya-baca | Gagal | `Permission denied` |
| File sudah dipindah atau dihapus | Gagal | `No such file or directory` |
| File kosong, gambar terpotong | Gagal | file kosong, `unexpected end of file` |
| Ekstensi tidak sesuai isi | Ditolak | isi bukan seperti ekstensinya |
| Audio tanpa FFmpeg | Ditolak | FFmpeg belum diaktifkan |
| Nama 254 byte, juga saat bentrok | Jalan | |
| Nama berisi `:` dan `?` | Jalan | |

## Belum diuji, hanya dari kode

| Platform | Risiko |
| --- | --- |
| Intel Mac | `.dmg` yang ada hanya untuk Apple Silicon, jadi **tidak bisa dibuka**. Perlu build `x86_64` atau universal. |
| Mac lain | App belum dinotarisasi: Gatekeeper memblokir sampai diizinkan di Pengaturan Sistem > Privacy & Security. |
| macOS di bawah 13.3 | Tidak didukung. |
| Windows | Installer dibangun CI tapi belum pernah dicoba. SmartScreen akan memperingatkan. Installer perlu internet kalau WebView2 belum ada. |
| Windows | Path di atas 260 karakter bisa ditolak FFmpeg. |
| Windows | Deteksi FFmpeg hanya di lokasi umum (termasuk winget dan Chocolatey); selain itu pilih manual. |
| Linux | Belum ada konfigurasi installer. |

## Belum diuji di macOS

Drive jaringan (SMB, NFS), folder iCloud yang filenya belum terunduh, menolak izin folder Desktop/Dokumen, dan
tombol Salin perintah serta link ffmpeg.org di app asli.
