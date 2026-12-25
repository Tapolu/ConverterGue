# Panduan

## Mulai

Saat pertama dibuka, app menampilkan panduan awal: fitur yang sudah siap, penyimpanan, dan FFmpeg. Panduan bisa
dibuka lagi dari **Pengaturan → Tentang → Buka panduan awal**.

## Konversi

1. Tarik file atau folder ke jendela, atau klik **Pilih file**.
2. Pilih tujuan di tiap baris, atau **Ubah semua ke...**.
3. Atur opsi (kualitas, ukuran, ketajaman PDF, pemisah CSV) dan folder hasil di bagian bawah. Bawaannya folder file asal.
4. Klik **Konversi**.

File asal tidak pernah diubah. Kalau nama hasil sudah dipakai, app menyimpan sebagai "nama (1)".

## PDF

- Gambar, TXT, atau Markdown bisa jadi PDF. Untuk menggabungkan beberapa gambar jadi satu PDF, pilih **PDF** di sebelah
  **Gabungkan jadi**.
- PDF jadi PNG atau JPG menghasilkan folder berisi satu gambar per halaman. Ketajaman bawaannya 150 DPI.
- PDF jadi TXT hanya mengambil teks. Hasil scan belum bisa (belum ada OCR), dan PDF berpassword ditolak.

## Foto iPhone (HEIC)

Di macOS, HEIC bisa jadi JPG, PNG, WebP, BMP, atau PDF, termasuk digabung dengan gambar lain jadi satu PDF. Yang
diambil hanya foto utamanya: HDR, Live Photo, lokasi, dan metadata lain tidak ikut. Belum ada di Windows dan Android.

## Audio dan video

Butuh FFmpeg yang kamu pasang sendiri. App tidak mengunduh atau memasang apa pun.

| Sistem | Perintah |
| --- | --- |
| macOS (perlu [Homebrew](https://brew.sh)) | `brew install ffmpeg` |
| Windows (belum diuji) | `winget install Gyan.FFmpeg` |
| Debian, Ubuntu (belum diuji) | `sudo apt install ffmpeg` |

Lalu buka **Pengaturan → Audio dan video**, klik tombol untuk memakai FFmpeg yang ditemukan, atau
**Pilih file FFmpeg**. `ffprobe` harus ada di folder yang sama.

## Kalau gagal

Klik **Kenapa gagal?** di baris yang gagal. Penyebab yang umum ada di [QC.md](QC.md).

## Tampilan

**Pengaturan → Tampilan**: tema terang atau gelap, 10 warna, 4 pola latar, gambar sendiri, dan kepekatan panel.

## Baris perintah

```sh
convertergue formats                              # semua pasangan yang didukung
convertergue inspect file                         # kenali format dari isinya
convertergue convert *.png --to webp -o hasil     # folder hasil harus sudah ada
convertergue convert foto.png --to jpeg --rename  # jangan gagal kalau nama sudah dipakai
convertergue pack catatan.md folder --to zip
convertergue pack 1.jpg 2.jpg --to pdf
convertergue convert dokumen.pdf --to png --dpi 300
convertergue extract paket.zip
convertergue engine use                           # aktifkan FFmpeg
convertergue history
```

Tambahkan `--json` untuk keluaran yang bisa dibaca script, `--lang en` untuk bahasa Inggris. Kode keluar: 0 semua
berhasil, 1 ada file yang gagal, 2 argumen salah. Daftar opsi: `convertergue convert --help`.

Dari source, ganti `convertergue` dengan `pnpm cli`.
