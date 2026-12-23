# ADR 0001: Satu crate core, bukan sepuluh

Status: diterima, 23 Desember 2026

Master prompt mengusulkan crate terpisah untuk domain, detection, registry, scheduler, storage, platform, dan
tiap engine. Di M1 semuanya digabung di `crates/core` sebagai modul, karena batasnya belum teruji dan crate
kosong cuma menambah kerja.

Dipecah ketika ada alasan nyata: SQLite (M3), proses eksternal seperti FFmpeg (M4), atau build WASM.

Konsekuensi: perubahan engine mengompilasi ulang seluruh core. Batas antar modul dijaga lewat `pub(crate)`.

Kode error `UNSUPPORTED_STRUCTURE` dan `NOT_FOUND` ditambahkan di luar daftar master prompt, supaya
"JSON bertingkat ke CSV" dan "file tidak ada" bisa dibedakan dari file rusak.
