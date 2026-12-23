# Ukuran dan performa

Diukur 23 Desember 2026 di satu mesin: Apple M6, RAM 16 GB, macOS 27, build rilis arm64.
Angka di mesin lain akan berbeda. Windows, Linux, dan Intel Mac belum diukur.

## Ukuran

| Berkas | Ukuran |
|---|---|
| `ConverterGue.app` | 9,6 MB |
| Installer `.dmg` | 4,3 MB |
| CLI `convertergue` | 5,3 MB |

FFmpeg tidak ikut dibundel, jadi tidak terhitung.

## App desktop

- Halaman muncul sekitar 0,27 detik setelah dijalankan. Peluncuran pertama sebuah salinan baru bisa beberapa
  detik lebih lama (terukur 5,8 detik sekali).
- RAM saat diam: proses app 29 MB (footprint). Total RSS termasuk proses WebKit 182 MB.

Daftar panjang (CSV kecil ke JSON, jadi yang terukur terutama beban daftar dan antrean):

| File | Masuk daftar | Konversi semua | Macet terlama |
|---|---|---|---|
| 1.000 | 0,3 dtk | 4,0 dtk | 17 ms |
| 3.000 | 0,6 dtk | 10,9 dtk | 127 ms |
| 10.000 | 1,1 dtk | 37 dtk | 971 ms |

Sebelum M5, 1.000 file butuh 8,3 detik dengan layar macet 5,3 detik, dan 3.000 file tidak selesai dalam batas
waktu uji. Sebabnya seluruh daftar disalin, dikirim, dan digambar ulang untuk setiap perubahan. Sekarang
pengiriman paling sering tiap 100 ms, baris yang tidak berubah tidak digambar ulang, dan baris di luar layar
tidak dihitung tata letaknya.

Setelah tampilan diubah (diukur pada versi dengan panel tembus pandang), 1.000 file tetap sama (4,0 dtk, macet 15 ms) dan 3.000 file
11,8 dtk (97 ms). Di 10.000 file jadi lebih berat: konversi 47 dtk dengan macet terlama 2,1 dtk (satu kali ukur).
Jendela harus kelihatan saat mengukur; kalau tertutup, macOS memperlambat timer dan angkanya menyesatkan.

## CLI

| Pekerjaan | Waktu | Puncak RAM |
|---|---|---|
| Start (`--version`) | < 0,01 dtk | 6 MB |
| PNG 6000x4000 ke JPEG | 0,5 dtk | 94 MB |
| PNG 6000x4000 ke WebP | 0,5 dtk | 221 MB |
| CSV 500.000 baris (20 MB) ke JSON | 0,7 dtk | 1,1 GB |
| CSV 500.000 baris ke YAML | 2,1 dtk | 1,1 GB |
| 1.000 PNG 640x480 ke JPEG | 10,6 dtk | 11 MB |
| 855 MB gambar ke ZIP | 10,6 dtk | 8 MB |

## Yang boros

- **RAM untuk data tabel besar**, sekitar 50x ukuran file. File mendekati batas 64 MB bisa butuh sekitar 3 GB.
  Perbaikannya membaca dan menulis secara streaming.
- Antrean mengerjakan satu file pada satu waktu. Memakai beberapa core bisa mempercepat batch besar.
