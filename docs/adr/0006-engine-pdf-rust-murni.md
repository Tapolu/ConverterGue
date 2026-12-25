# ADR 0006: PDF dikerjakan dengan crate Rust murni

Status: diterima, 24 Desember 2026. Dipilih owner.

## Keputusan

| Arah | Engine |
|---|---|
| PDF ke PNG/JPG | `hayro` |
| PDF ke TXT | `hayro`, dengan penyusunan baris sendiri |
| Gambar, TXT, Markdown ke PDF | `krilla`, font Noto Sans Regular (OFL-1.1) ikut di binary |

Urutan M7: PDF, lalu HEIC, OCR, Office.

`pdf-extract` sempat disetujui lalu dibuang: baris dan butir daftar yang terbungkus tergabung jadi satu pada file uji, dan ia
membawa parser PDF kedua.

## Alasan

Tidak ada biner C++ yang harus dibundel per platform, build Windows dan Android tetap lewat `cargo`, dan file PDF
yang tidak tepercaya tidak diproses kode C++.

PDFium (mesin PDF Chrome) lebih matang dan sekitar 4 MB per platform. Ditolak untuk sekarang. Kalau hasil `hayro` atau
penyusunan teksnya ternyata terlalu sering meleset pada file nyata, PDFium yang dipertimbangkan lagi.

## Aturan

- PDF berpassword ditolak.
- PDF tanpa teks (hasil scan) ditolak saat diminta jadi TXT, sampai ada OCR.
- PDF ke gambar selalu menghasilkan folder, satu file per halaman.
- Gambar ke PDF tidak mengompres ulang JPEG. EXIF dibuang; rotasinya diterapkan di halaman.
- Karakter yang tidak ada di font ditolak, bukan diganti kotak kosong.
- PDF ke Word tidak ditawarkan: tidak ada engine offline yang hasilnya layak.

## Batas yang diterima

- `hayro` masih muda, jadi PDF dibaca di proses anak (di bawah).
- Teks disusun dari posisi huruf. Tabel dan kolom tidak dipulihkan.
- TXT dan Markdown ke PDF hanya tata letak sederhana, satu jenis huruf.

## Proses anak

File PDF yang dirancang khusus bisa membuat parser berputar lama atau meminta memori tanpa batas (gambar raksasa,
aliran yang mengembang, form bertingkat). Karena itu PDF ke gambar dan ke teks dijalankan oleh program itu sendiri
dengan argumen tersembunyi (`worker.rs`). Heap-nya dibatasi 2 GB oleh crate `cap` (MIT/Apache-2.0, disetujui owner);
ia dimatikan kalau dibatalkan atau 120 detik tanpa kemajuan, dan ikut berhenti kalau induknya mati. Thread tidak cukup,
karena kegagalan alokasi mematikan seluruh proses.

Android tidak bisa menjalankan programnya sendiri sebagai proses anak, jadi di sana dikerjakan di proses yang sama.
Gambar dan teks ke PDF tetap di proses induk, karena tidak membaca PDF dari luar.

## Belum dipilih

HEIC diputuskan di [ADR 0007](0007-heic-lewat-macos.md). OCR dan Office diputuskan saat gilirannya.
