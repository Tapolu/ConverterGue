#!/bin/sh
# Membangun .apk release lalu menandatanganinya. Kata sandi keystore diketik sendiri saat diminta apksigner.
# Pakai: scripts/android-release.sh /path/ke/keystore.jks
# Butuh variabel lingkungan di docs/ANDROID.md, dan `tauri android init` sudah pernah dijalankan.
set -eu

keystore=${1:?"pakai: scripts/android-release.sh <keystore.jks>"}
[ -f "$keystore" ] || { echo "keystore tidak ada: $keystore" >&2; exit 1; }
keystore=$(cd "$(dirname "$keystore")" && pwd)/$(basename "$keystore")
cd "$(dirname "$0")/.."

gradle=apps/client/src-tauri/gen/android/app/build.gradle.kts
# Lint rilis butuh library tambahan dari internet, jadi dimatikan.
grep -q checkReleaseBuilds "$gradle" || sed -i '' 's/^    buildTypes {$/    lint { checkReleaseBuilds = false }\
    buildTypes {/' "$gradle"

pnpm --filter @convertergue/client tauri android build --apk --target aarch64

out=apps/client/src-tauri/gen/android/app/build/outputs/apk/universal/release
signed=$out/ConverterGue-release.apk
"$ANDROID_HOME/build-tools/36.0.0/apksigner" sign --ks "$keystore" --out "$signed" "$out/app-universal-release-unsigned.apk"
"$ANDROID_HOME/build-tools/36.0.0/apksigner" verify "$signed"
# Kalau manifest release tidak tersalin, build tetap sukses tetapi .apk bisa memakai jaringan.
permissions=$("$ANDROID_HOME/build-tools/36.0.0/aapt2" dump permissions "$signed")
if echo "$permissions" | grep -qE 'INTERNET|ACCESS_LOCAL_NETWORK'; then
    rm -f "$signed"
    echo "gagal: .apk masih meminta izin jaringan" >&2
    exit 1
fi
echo "Siap: $signed"
