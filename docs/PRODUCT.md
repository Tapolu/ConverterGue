# Produk

Pengguna memilih file, app mengenali isinya, menampilkan tujuan yang memang didukung, lalu mengonversi di
perangkat. App desktop dan CLI memakai mesin yang sama.

## Pembanding: omni-convert.com

Dicek dari halaman depannya, 23 Desember 2026. Situs itu juga menyatakan konversinya lokal di browser tanpa
upload, jadi "file tidak diupload" bukan pembeda.

| | omni-convert.com | ConverterGue |
|---|---|---|
| Bentuk | Web app (WASM, WebCodecs) | App native + CLI |
| Otomasi/script | Tidak disebut | CLI dengan output JSON |
| Hasil | Diunduh satu per satu atau ZIP | Langsung ke folder tujuan |
| Source terbuka | Tidak disebut | Direncanakan |
| Cakupan saat ini | Klaim 60+ format dan tool | 15 format dan folder; 9 format audio/video dengan FFmpeg |

Ide yang layak diambil: HEIC ke JPG, hapus EXIF/GPS, gabung/pisah PDF, kompres gambar dan video.
Fitur ditulis sendiri; teks, tampilan, dan aset situs itu tidak disalin.

## Di luar MVP

Server, akun, iklan, telemetry, transfer P2P, PDF ke DOCX yang identik, plugin pihak ketiga.
