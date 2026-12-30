# First playable build validation

Tested with the local synthetic [Subsonic fixture](../../tests/README.md) and 20-second nonmusical MP3 test tones. No personal server credentials were used.

| Check | Result |
| --- | --- |
| Frozen pnpm install, Oxfmt, rustfmt, Oxlint, svelte-check and Clippy | Passed |
| TypeScript tests | 4 passed covering queue occurrences, offline advance, reorder, prefetch, timed lyrics and accent parsing |
| Rust tests | 8 passed covering Subsonic responses, token requests, recommendation fallback, lyrics, concurrent range reads, interrupted transfers, pins and eviction |
| Linux x86-64 | Release binary launched in a private virtual X display. Connected to the fixture, loaded artwork, played a track and observed changing playback progress and timed lyrics. RPM built. |
| Android API 37 x86-64 emulator | Installed the debug APK. Verified login, saved credential reuse, recommendations, grouped search, album playback, timed lyrics, Media3 state, background track advance, Android Back and offline queue drag. |
| Server outage | Removed the emulator's reverse connection. Observed cached playback, pinned a cached track, force-stopped, reopened offline and resumed at the saved position. Moved an unavailable track ahead of a cached track, skipped to the cached track and reconnected. The pending track remained first. |

## Still to validate

- Physical ARM64 device with the screen locked on a long drive, Bluetooth changes, audio focus interruptions, Data Saver, intermittent packet loss and low storage. The emulator outage disconnected a local server. It did not reproduce a moving cellular connection.
- Real Navidrome with and without AudioMuse-AI, actual NaviBeat metadata, server transcoding preferences and a second Subsonic implementation. Test short bodies, unsupported codecs, large playlists and changed passwords.
- macOS and Windows playback and credential stores. Linux RPM installation on a fresh machine. Release signing and store distribution are outside this development build.
