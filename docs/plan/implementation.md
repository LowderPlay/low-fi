# Low-fi first playable build

1. Scaffold a pnpm workspace, typed Svelte views and the Tauri shell. Check Linux and Android toolchains early. Use Oxfmt, Oxlint, svelte-check, Clippy and rustfmt.
2. Connect to one server account. Keep authentication in Rust, allow opt-in OS credential storage and restore account-specific library snapshots without a connection.
3. Exercise favorites, playlists, album and song search, similar songs and lyrics against a local test service. Preserve server order and duplicate occurrences.
4. Send short-lived localhost media URLs to the desktop audio element and Android Media3. Verify downloaded and temporary copies, range reads and failed transfers. Reorder the queue while offline and verify reconnection preserves it.
5. Check the After hours phone and wide layouts, navigation, controls and saved preferences. Build a Linux executable and Android APK. Record evidence and remaining device checks separately.
