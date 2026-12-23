# ADR 0003: SQLite untuk data app, dan arsip dianggap tidak tepercaya

Status: diterima, 23 Desember 2026

Pengaturan, preset, dan riwayat ada di satu file SQLite di folder data app, dipakai bersama oleh app dan CLI.
Isi file tidak pernah disimpan. Riwayat memuat nama, lokasi hasil, status, dan kode error; bawaan 30 hari dan bisa
dimatikan. Versi skema ada di `user_version`; database dari versi lebih baru ditolak dan tidak diubah. Kalau database
tidak bisa dibuka, app tetap jalan dengan penyimpanan sementara dan mengatakannya di Pengaturan.

Arsip diekstrak ke folder sementara milik kita, lalu dipindah ke tujuan hanya kalau seluruhnya berhasil. Path absolut,
`..`, dan huruf drive membuat seluruh arsip ditolak, bukan dilewati, karena arsip seperti itu patut dicurigai.
Link tidak pernah dibuat, jadi tidak ada jalan keluar dari folder tujuan.
