#!/usr/bin/env bash
set -euo pipefail

keystore=${1:?Expected a PKCS12 keystore}
output=${2:?Expected an output APK path}
: "${ANDROID_KEYSTORE_PASSWORD:?Missing Android keystore password}"
signer="$ANDROID_HOME/build-tools/36.0.0/apksigner"
release=src-tauri/gen/android/app/build/outputs/apk/universal/release

"$signer" sign --ks "$keystore" --ks-key-alias low-fi \
  --ks-pass env:ANDROID_KEYSTORE_PASSWORD --v4-signing-enabled false \
  --out "$output" "$release/app-universal-release-unsigned.apk"
"$signer" verify --verbose --print-certs "$output"
