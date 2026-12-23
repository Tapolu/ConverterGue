# ADR 0002: Path file dipegang Rust, UI hanya melihat snapshot

Status: diterima, 23 Desember 2026

Dialog dan drag & drop ditangani di Rust. WebView menerima `Snapshot` berisi id, nama, dan status, lalu mengirim
perintah berdasarkan id. Path yang ikut terkirim hanya untuk ditampilkan (folder tujuan dan pesan error). Akibatnya WebView tidak punya izin filesystem, shell, atau dialog, dan halaman yang
bermasalah tidak bisa meminta konversi path sembarangan.

Antrean ada di `crates/core` supaya bisa dites tanpa Tauri. Satu file diproses pada satu waktu; konkurensi
ditambah setelah ada benchmark memori. Setiap snapshot punya `revision` karena event bisa tiba tidak berurutan.
