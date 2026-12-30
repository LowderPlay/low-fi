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

The debug-signed APK is under `src-tauri/gen/android/app/build/outputs/apk/universal/debug/`. Its two ABIs cover modern ARM64 devices and the x86-64 emulator. A production release requires a separate private signing key. Keep keystores outside Git.

## Checks

```sh
pnpm format:check
pnpm lint
pnpm test
cargo test --manifest-path src-tauri/Cargo.toml
```

Use `pnpm format` to apply Oxfmt and rustfmt. The lint script runs Oxlint, the [frontend layer check](../architecture/frontend.md), svelte-check and Clippy. See the [local fixture](../../tests/README.md) for end-to-end testing.
