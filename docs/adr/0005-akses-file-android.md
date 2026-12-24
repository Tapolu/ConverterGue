# ADR 0005: Di Android, file disalin masuk dan keluar lewat Rust

Status: **diterima**, 24 Desember 2026. Sudah dikerjakan dan dicoba di emulator, belum di HP asli.

## Masalah

`crates/core` bekerja dengan path: membaca file asal, menulis file sementara di folder tujuan, lalu memberi nama tanpa
menimpa. Di Android, pemilih file memberi content URI. URI bukan path, tidak punya folder induk, dan izin bacanya
sementara (`tauri-plugin-dialog` 2.9 memakai `ACTION_GET_CONTENT`).

## Keputusan

Core tidak berubah. Lapisan app di Android menyalin file ke folder milik app, mengonversi di sana, lalu menyalin
hasilnya ke lokasi yang dipilih pengguna.

1. **Masuk.** Rust membuka URI hanya untuk dibaca dengan `tauri-plugin-fs`, mengambil nama tampilannya
   (`app.path().file_name`), lalu menyalinnya ke `cache/masuk/<nomor>/<nama>` segera setelah dipilih. Path salinan itu
   yang masuk ke `Queue`.
2. **Konversi.** Folder tujuan queue dikunci ke `cache/hasil/`. Semua aturan core tetap berlaku.
3. **Keluar.** Pengguna menekan "Simpan" pada hasil. Rust membuka dialog simpan sistem (`ACTION_CREATE_DOCUMENT`),
   lalu menulis ke URI yang dikembalikan.
4. **Bersih-bersih.** Kedua folder dikosongkan saat daftar jadi kosong dan saat app dibuka. Tidak per file, karena
   pekerjaan gabungan memakai salinan yang sama dan core tidak membuka path masukannya.

WebView tetap hanya melihat id, nama, dan status, sesuai [ADR 0002](0002-file-dipegang-rust.md). Tidak ada izin
filesystem atau dialog baru untuk WebView, dan app tidak meminta izin penyimpanan Android.

## Aturan yang harus dijaga

- **Tidak menimpa.** Dialog sistem bisa mengizinkan pengguna memilih file yang sudah ada. Kalau dokumen tujuan tidak
  kosong, tolak dengan `OUTPUT_EXISTS` dan jangan tulis apa pun.
- **File asal tidak berubah.** URI masuk tidak pernah dibuka untuk ditulis.
- **Nama dari luar tidak tepercaya.** Nama tampilan diisi app lain. Ambil komponen terakhir saja; tolak nama kosong,
  `.`, `..`, atau yang berisi `/` dan NUL; batasi panjangnya.
- **Gagal harus terlihat.** Ruang habis atau URI tidak bisa dibaca menghasilkan error pada file itu. Kalau penulisan
  hasil gagal di tengah, beri tahu bahwa file di tujuan tidak lengkap.
- **Hasil belum disimpan itu sementara.** UI harus mengatakannya, karena hasil di cache hilang saat app dibuka lagi.

## Cakupan versi pertama

| Fitur | Di Android |
| --- | --- |
| Gambar, data, teks | ya |
| Gabungkan beberapa file jadi arsip | ya |
| Ekstrak ZIP dan TAR (hasilnya folder) | tidak; rute disembunyikan |
| Pilih folder, folder tujuan | tidak |
| Audio dan video | tidak ([ADR 0004](0004-ffmpeg-milik-pengguna.md)) |
| Riwayat | nama dan status saja, tanpa "Buka lokasi" |

GZ berisi satu file, jadi tetap bisa. Rute yang tidak didukung dibuang di lapisan app, bukan di `registry.rs`, supaya
CLI dan desktop tidak terpengaruh. Setiap rute yang ditampilkan harus dicoba dengan file nyata di Android.

## Konsekuensi

- File tersimpan dua kali selama diproses, jadi file besar butuh ruang kosong kira-kira dua kali ukurannya.
- Menyimpan banyak hasil berarti satu dialog per file. Gabungkan jadi arsip dulu kalau mau sekali simpan.
- Kalau file berasal dari penyedia cloud (misalnya Drive), penyedia itu bisa mengunduhnya lewat jaringan. App sendiri
  tetap tidak memakai jaringan.
- `tauri-plugin-fs` jadi dependency langsung (sekarang sudah ikut lewat plugin dialog; MIT atau Apache-2.0).
- Dokumen kosong atau setengah jadi di tujuan tidak bisa dihapus tanpa kode Kotlin sendiri.
- Menyalin file masuk belum punya progres atau tombol batal.
- Memilih file yang sama dua kali membuat dua baris, karena tiap pilihan punya salinan sendiri.
- Jenis dokumen saat menyimpan harus cocok dengan ekstensi. Kalau tidak, Android menamai file kembar
  `foto.jpg (1)`. TOML dan YAML dikirim sebagai `application/octet-stream`.

## Alternatif yang ditolak untuk sekarang

- **Core membaca dan menulis file descriptor.** Menghindari salinan, tapi deteksi, penulisan tanpa menimpa, dan arsip
  di core semuanya bergantung pada path.
- **Otomatis simpan ke Downloads lewat MediaStore.** Tanpa dialog, tapi butuh plugin Kotlin sendiri dan aturan berbeda
  untuk Android di bawah 10 (`minSdk` sekarang 24).
- **Izin `MANAGE_EXTERNAL_STORAGE`.** Memberi path asli, tapi aksesnya ke seluruh penyimpanan, jauh lebih luas dari
  yang dibutuhkan, dan dibatasi Google Play.

## Pembuktian

Sudah, di emulator Android 37.2 arm64:

- Nama dan isi terbaca dari Downloads lewat pemilih bawaan.
- Dokumen baru menerima hasil, dan dokumen yang sudah berisi melaporkan ukuran aslinya (diuji dengan build sementara
  yang membaca ulang ukuran setelah menulis).
- Menulis tanpa menimpa jalan di folder cache app.

Belum:

- Foto, penyedia cloud, dan HP asli.
- Gambar besar (memori).
- Penolakan `OUTPUT_EXISTS` dari ujung ke ujung: pemilih di emulator tidak mengizinkan memilih file yang sudah ada,
  dan nama yang sama otomatis diberi ` (1)`.
