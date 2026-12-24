# Android

Status: `.apk` debug terbangun dan dicoba di emulator (Android 37.2, arm64), 24 Desember 2026. Konversi gambar, data,
teks, GZ, dan gabung arsip jalan. Di HP asli baru dicoba sebentar, jadi Android belum boleh disebut "verified".

Cara pakai: Pilih file, pilih tujuan, Konversi, lalu tekan **Simpan** pada tiap hasil. Yang belum disimpan hilang saat
app ditutup. Cara kerjanya di [ADR 0005](adr/0005-akses-file-android.md).

Yang dicoba:

- 28 konversi dari PNG, JPEG, WEBP, BMP, CSV, JSON, TOML, YAML, Markdown, TXT, dan GZ: hasilnya identik byte per byte
  dengan CLI di Mac. YAML ke CSV dan JSON ke TOML ditolak dengan alasan yang jelas karena bentuk datanya.
- Gabung ke ZIP, TAR, dan TAR.GZ selesai (isinya tidak dibandingkan).
- Simpan lewat dialog sistem, termasuk nama kembar dan batal.
- ZIP, audio: tidak ditawari tujuan, dan permintaan ekstrak ditolak di Rust.
- Salinan sementara terhapus saat daftar kosong dan saat app dibuka. Riwayat tampil tanpa "Buka lokasi". Lebar 360 dp
  tidak perlu geser ke samping.

Di HP asli (Samsung SM-A075F, Android 16): terpasang, dan pemilik mencoba konversi satu gambar.

Tata letak HP (navigasi di bawah, tombol 48 px, opsi dilipat) hanya berlaku saat platformnya Android. Daftar file,
hasil, dan Pengaturan dicek di emulator berukuran 720x1600; di HP baru layar awal yang dicek.

Belum dicoba: Foto dan penyedia cloud, gambar besar, rotasi.

Catatan dari emulator (bukan bug app sejauh yang diperiksa):

- Daftar Downloads di pemilih sistem menampilkan `0 B` untuk file yang baru disimpan, padahal disk dan MediaStore
  mencatat ukuran benar.
- Tangkapan layar emulator kadang memperlihatkan baris bayangan setelah memilih beberapa file. Tangkapan dari dalam
  WebView benar.

`.apk` debug sekitar 220 MB karena membawa simbol debug. Ukuran release belum diukur. Kalau membengkak setelah build
berulang, hapus `.apk` dan folder `app/build/intermediates/incremental`, lalu build lagi.

## Membangun

Pasang variabel di bagian bawah, lalu dari root repo:

```sh
pnpm --filter @convertergue/client tauri android init --ci --skip-targets-install
pnpm --filter @convertergue/client tauri android build --debug --apk --target aarch64
```

Hasilnya `apps/client/src-tauri/gen/android/app/build/outputs/apk/universal/debug/app-universal-debug.apk`.

`gen/` tidak masuk git, dan `init` memasang ikon bawaan Tauri. Ganti dengan ikon app:

```sh
cd apps/client
pnpm tauri icon src-tauri/icons/icon.svg -o /tmp/ikon
cp -R /tmp/ikon/android/. src-tauri/gen/android/app/src/main/res/
```

## Dependency untuk build

Versi mengikuti template `tauri-cli` 2.13.1 (compileSdk/targetSdk 37, Android Gradle Plugin 9.5.2, Kotlin 2.2.10,
Gradle 9.9.2) dan [tabel kompatibilitas AGP 9.5](https://developer.android.com/build/releases/agp-9-5-0-release-notes).
Prasyarat umum: [Tauri 2](https://v2.tauri.app/start/prerequisites/).

Lokasi: semua di drive eksternal, di bawah `/Volumes/KYO/Developer/`. Ukuran unduhan diambil dari repositori
resminya; ukuran terpasang yang bertanda `±` adalah perkiraan. Kolom "Sudah ada?" adalah keadaan **sebelum** setup;
sekarang semuanya sudah terpasang (`android-sdk/` 8,8 GB termasuk NDK 2,8 GB, `gradle/` 1,2 GB, emulator baru di
`android-home/` 3 GB).

| Nama | Versi | Ukuran | Sudah ada? | Lisensi | Lokasi |
| --- | --- | --- | --- | --- | --- |
| JDK Temurin (minimal 17) | 21.0.13.1 | unduh 191 MB | belum (ada Oracle JDK 26, belum dicoba untuk Android) | GPL-2.0 + Classpath Exception | `jdk/` |
| SDK Command-line Tools | terbaru (mac arm64) | unduh 142 MB | belum | Android SDK License | `android-sdk/cmdline-tools/latest` |
| NDK | 28.2.13676358 (bawaan AGP 9.5) | unduh 908 MB, terpasang ±3 GB | belum | Android SDK License | `android-sdk/ndk/` |
| SDK Platform | android-37.0 | 64 MB | ada di internal | Android SDK License | `android-sdk/platforms/` |
| SDK Build-Tools | 36.0.0 | 185 MB terpasang | ada di internal | Android SDK License | `android-sdk/build-tools/` |
| SDK Platform-Tools (`adb`) | 37.0.1 | 37 MB terpasang | ada di internal | Android SDK License | `android-sdk/platform-tools/` |
| Emulator (opsional, untuk mencoba) | 37.1.11 | 1,1 GB terpasang | ada di internal | Android SDK License | `android-sdk/emulator/` |
| System image (opsional) | android-37.2 Google Play arm64 | 4,2 GB terpasang | ada di internal | Android SDK License | `android-sdk/system-images/` |
| Rust target | `aarch64-linux-android` (rustc 1.100.1) | unduh 29 MB | belum | MIT / Apache-2.0 | `rustup/` |
| Gradle | 9.9.2 | unduh 129 MB | belum (cache internal: 9.6.0 dan 9.9.3) | Apache-2.0 | `gradle/` |
| AGP, Kotlin, AndroidX, Material | diambil Gradle saat build pertama | ±0,5 sampai 1 GB | belum di lokasi baru | Apache-2.0 (JUnit 4 untuk tes: EPL-1.0) | `gradle/` |

Sudah tersedia: Node 26.13.1, pnpm 12.30.1, rustup 1.29.4, `@tauri-apps/cli` 2.13.

Tidak dibutuhkan:

- Android Studio. Command-line Tools cukup.
- Target `armv7`, `i686`, `x86_64`. Perlu hanya kalau `.apk` harus jalan di HP 32-bit atau emulator x86.
  `tauri android init` memasang keempatnya kecuali diberi `--skip-targets-install`.

Variabel yang dipakai saat build (tidak perlu ditulis ke profil shell):

```sh
export JAVA_HOME=/Volumes/KYO/Developer/jdk/jdk-21.0.13.1+2/Contents/Home
export ANDROID_HOME=/Volumes/KYO/Developer/android-sdk
export NDK_HOME=$ANDROID_HOME/ndk/28.2.13676358
export GRADLE_USER_HOME=/Volumes/KYO/Developer/gradle
export ANDROID_USER_HOME=/Volumes/KYO/Developer/android-home
export ANDROID_AVD_HOME=$ANDROID_USER_HOME/avd
export PATH=/opt/homebrew/opt/rustup/bin:$ANDROID_HOME/platform-tools:$PATH
```

Lisensi Android SDK diterima pemilik komputer sendiri. `sdkmanager` di Command-line Tools terbaru sudah
diganti Android CLI, yang menampilkan syaratnya lalu **langsung mengunduh tanpa bertanya**. Jadi menjalankan
perintah pasang berarti menerima [syaratnya](https://developer.android.com/studio/terms). CLI itu juga mengumpulkan
data pemakaian (matikan dengan `--no-metrics`) dan menaruh sekitar 260 MB di `~/.android`.

## Ditunda sampai setelah M7

Dilaporkan pemilik dari HP asli, 24 Desember 2026. Penyebabnya belum diperiksa.

- Saat digulung ke bawah, panel terlihat tembus dan kurang pas dengan layar.
- Animasi saat disentuh dan digulung masih terasa datar.

## Yang tidak jalan di Android

| Bagian | Keadaan |
| --- | --- |
| Pilih folder, folder tujuan | `blocking_pick_folder(s)` hanya ada di desktop. Tombolnya disembunyikan. |
| Ekstrak ZIP, TAR, TAR.GZ | Hasilnya folder. Rutenya disembunyikan dan ditolak di Rust. |
| Audio dan video | Tidak ada FFmpeg milik pengguna. |
| Gambar latar sendiri | Butuh dialog file yang belum disesuaikan. Disembunyikan. |
| "Buka lokasi" | `reveal_item_in_dir` tidak didukung. Diganti "Simpan"; di Riwayat disembunyikan. |
| Drag & drop, ukuran jendela | Tidak berlaku di HP. |

## Sebelum `.apk` dibagikan ke orang lain

- Manifest bawaan template meminta izin `INTERNET` dan `ACCESS_LOCAL_NETWORK`. Untuk app offline ini perlu dibuang
  atau dijelaskan.
- `THIRD_PARTY_NOTICES.md` baru mencakup macOS dan Windows, belum AndroidX, Kotlin, dan crate khusus Android.
- Build release dan keystore belum ada.
- Belum ada review kode terpisah untuk bagian Android.
