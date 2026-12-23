# ADR 0004: Memakai FFmpeg milik pengguna, tidak dibundel

Status: diterima untuk M4, 23 Desember 2026. Pembundelan menunggu keputusan owner.

FFmpeg tersedia sebagai LGPL, tapi build yang umum (termasuk Homebrew 9.1 di mesin ini) memakai `--enable-gpl` karena
x264 dan x265. Membagikan build itu bersama app membawa kewajiban GPL, termasuk source yang sesuai. H.264 dan AAC juga
punya urusan paten yang terpisah dari lisensi copyright. Karena itu app hanya menjalankan FFmpeg yang sudah terpasang.

- Tidak pernah dijalankan sebelum pengguna memilihnya di Pengaturan atau `engine use`. PATH tidak dipakai, dan WebView
  tidak bisa mengirim path-nya.
- Tujuan hanya ditampilkan kalau encoder-nya ada di build itu.
- Dijalankan tanpa shell dan dengan environment kosong. Hanya protokol `file` yang diizinkan, dan jenis wadah ditetapkan
  dari hasil deteksi, supaya playlist yang menyamar tidak bisa membaca file atau alamat lain.
- Codec yang sudah cocok disalin tanpa encode ulang. Metadata video dibuang karena sering memuat lokasi GPS; tag lagu
  dibawa.

Kalau nanti dibundel: build LGPL sendiri tanpa x264/x265 (H.264 lewat VideoToolbox dan Media Foundation), dengan resep,
checksum, dan notice yang disimpan di repo.
