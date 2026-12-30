# Building Low-fi

Use pnpm 11, Node 22.22 or later in the Node 22 line, stable Rust and the Tauri 2 native development dependencies. The Linux build used Fedora 44, GTK 3 and WebKitGTK 4.1. Desktop playback requires a working media backend with MP3 support. Linux saved passwords use a running Secret Service provider.

Run from the repository root.

```sh
pnpm install --frozen-lockfile
pnpm tauri dev
```

The Vite-only command omits Tauri IPC and cannot sign in. To build the Linux binary and RPM run `pnpm tauri build --bundles rpm`. The output is under `src-tauri/target/release/`.

## Android

The Android project is checked in. Keep its Media3 integration and permissions intact. This build used JDK 25 from Android Studio, Android SDK platform 36, build tools 36 and NDK 30.0.16248370. Set JAVA_HOME to the JDK, ANDROID_HOME to the SDK and NDK_HOME to the installed NDK directory. Include the JDK bin and SDK platform-tools on PATH.

```sh
rustup target add aarch64-linux-android x86_64-linux-android
pnpm tauri android build --debug --apk --target x86_64 aarch64
```

The debug-signed APK is under `src-tauri/gen/android/app/build/outputs/apk/universal/debug/`. Its two ABIs cover modern ARM64 devices and the x86-64 emulator. Release builds use a separate private signing key.

## Release packages

The [Build packages workflow](../../.github/workflows/packages.yml) runs manually or on a pushed tag matching `v*`. It uploads three workflow artifacts containing a signed ARM64 APK, unsigned x86-64 Linux packages (AppImage, RPM and DEB) and an unsigned x64 Windows NSIS installer. Each platform builds independently. Manual runs stop after uploading workflow artifacts. On a tag push, all three builds must succeed before the workflow publishes a GitHub release with generated notes and all five files attached individually. Obtainium can use the APK directly. Only the release job receives write access through the built-in GitHub token.

The application ID is `dev.lowderplay.lowfi`. Existing installations under the previous ID keep their own data. No accounts, queues or downloads are migrated. Before tagging, update the version in `src-tauri/tauri.conf.json`, `src-tauri/Cargo.toml` and `package.json`, regenerate the Cargo lockfile and verify the Android version code increased. Tags alone do not set the version.

### Android signing

Create the release key once outside the checkout. Keep a secure backup of both the keystore and its password for future updates.

```sh
keytool -genkeypair -storetype PKCS12 -keystore "$HOME/low-fi.p12" \
  -alias low-fi -keyalg RSA -keysize 3072 -validity 10000
```

Set two GitHub Actions repository secrets from a trusted terminal with GitHub CLI access to the repository. Enter the keystore password at the hidden prompt. Restrict release tags and manual builds to trusted revisions.

```sh
base64 < "$HOME/low-fi.p12" | tr -d '\n' | gh secret set ANDROID_KEYSTORE_BASE64
gh secret set ANDROID_KEYSTORE_PASSWORD
```

To build and sign locally from Bash, use a clean Android build directory to avoid packaging stale native libraries from other ABIs. The script uses Android build tools 36.0.0 and verifies the APK after signing.

```bash
pnpm tauri android build --apk --target aarch64
mkdir -p artifacts
(
  read -rsp 'Keystore password ' ANDROID_KEYSTORE_PASSWORD
  export ANDROID_KEYSTORE_PASSWORD
  bash scripts/sign-apk.sh "$HOME/low-fi.p12" artifacts/low-fi-arm64.apk
)
```

### Desktop

Run `pnpm tauri build --bundles deb,rpm,appimage` on Linux or `pnpm tauri build --bundles nsis` on Windows. Packages appear under `src-tauri/target/release/bundle/`.

## Checks

```sh
pnpm format:check
pnpm lint
pnpm test
cargo test --manifest-path src-tauri/Cargo.toml
```

Use `pnpm format` to apply Oxfmt and rustfmt. The lint script runs Oxlint, the [frontend layer check](../architecture/frontend.md), svelte-check and Clippy. See the [local fixture](../../tests/README.md) for end-to-end testing.
