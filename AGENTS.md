# ConverterGue

Konverter file desktop yang offline dan open source. Tauri 2 + Rust + React/TypeScript/Tailwind.
Nama dan package ID (`id.convertergue.desktop`) masih sementara. Rencana: `docs/ROADMAP.md`. Status: `docs/STATUS.md`.

## Perintah

Rust dipasang lewat Homebrew `rustup`, jadi PATH butuh `/opt/homebrew/opt/rustup/bin`.

| Perintah | Guna |
|---|---|
| `pnpm check` | Semua pemeriksaan; wajib lolos sebelum commit |
| `pnpm check:rust` / `pnpm check:web` | Sebagian saja (`check:rust` butuh `apps/client/dist` dari `check:web`) |
| `pnpm cli formats` | Jalankan CLI dari source |
| `pnpm bindings` | Perbarui tipe TypeScript setelah tipe Rust berubah |
| `pnpm app` / `pnpm app:build` | App dev / bundle macOS |

## CLI-first

- Fitur baru masuk ke `crates/core`, lalu CLI beserta tesnya, baru GUI.
- GUI dan CLI tidak boleh punya logika konversi sendiri.
- Output `--json` dan kode di `error.rs` adalah kontrak publik. Perubahan yang tidak kompatibel menaikkan `schemaVersion`.
- Untuk kerja di repo, utamakan CLI (`cargo`, `pnpm`, `git`, `gh`) dibanding MCP.

## Aturan produk

- Konversi tidak pernah memakai jaringan, menimpa file, atau mengubah file asal.
- Data yang akan hilang harus ditolak atau diberi catatan, jangan diam-diam.
- Format hanya masuk `registry.rs` jika ada tes dengan file nyata. Jangan menampilkan tombol atau format palsu.
- WebView hanya memanggil command milik app dan merujuk file lewat id, bukan path. Akses file atau shell dari WebView butuh ADR.
- Dependency baru: cek versi, perawatan, dan lisensi, lalu catat di `docs/LICENSES.md` bila lisensinya jenis baru.
- Platform disebut "verified" hanya kalau sudah dibuild dan dicoba di sana.

## Pembagian kerja

Sesi utama merangkap orchestrator, arsitek, dan implementer. Reviewer di `.claude/agents` dipakai di akhir milestone:

| Perubahan | Reviewer |
|---|---|
| `*.rs` | `rust-reviewer`; `rust-build-resolver` bila build macet |
| `*.tsx` | `react-reviewer` |
| Parser, path file, IPC, arsip | `security-reviewer` |
| Penanganan error | `silent-failure-hunter` |

Paralel hanya untuk file yang tidak beririsan, dan setelah kontrak di `crates/core` stabil.

## Izin

Tanya owner sebelum push, publish, tag, deploy, membeli apa pun, atau menetapkan lisensi.
Sumber skill dan alasan yang ditolak: `.claude/SOURCES.md`.
