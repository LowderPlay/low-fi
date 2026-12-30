# First playable build validation

Tested with the local synthetic [Subsonic fixture](../../tests/README.md) and 20-second nonmusical MP3 test tones. No personal server credentials were used.

| Check | Result |
| --- | --- |
| Frozen pnpm install, Oxfmt, rustfmt, Oxlint, svelte-check and Clippy | Passed |
| TypeScript tests | 24 passed covering library preferences, sorting, album pagination, instant mixes, download policies, queue selection and undo, gesture direction, release date ordering, playlist ownership, storage separation, artist and album metadata, autoplay, queue occurrences, offline advance, reorder, prefetch, timed lyrics and accent parsing |
| Rust tests | 13 passed covering notification favorites, download cancellation, quality isolation, bitrate selection, artist and album responses, Subsonic responses, token requests, recommendation fallback, lyrics, concurrent range reads, interrupted transfers, pins and eviction |
| Linux x86-64 | Release binary launched in a private virtual X display. Connected to the fixture, loaded artwork, played a track and observed changing playback progress and timed lyrics. RPM built. |
| Android API 37 x86-64 emulator | Installed the debug APK. Verified login, saved credential reuse, recommendations, grouped search, album playback, timed lyrics, Media3 state, background track advance, Android Back and offline queue drag. |
| Server outage | Removed the emulator's reverse connection. Observed cached playback, pinned a cached track, force-stopped, reopened offline and resumed at the saved position. Moved an unavailable track ahead of a cached track, skipped to the cached track and reconnected. The pending track remained first. |

## Follow-up validation

On Linux, searched for Lumi and played Window Seat from the middle of the results. The player queued recommendations from that track and advanced to Slow Motion under Autoplay. The next search result was Sunday Light. Confirmed temporary tracks have no clock icon and the sidebar lists only Downloads for offline music.

Tested a server response containing another owner’s generated playlist alongside the current user’s mixes. On Linux and the Android emulator, Rediscover appeared under Playlists and was excluded from Made for you. Checked the Android active lyric with a wrapped line. On Linux, opened an artist from a track, opened an album from the player, adjusted volume and mute, sought using the bottom slider and observed the transition from Favorites to Autoplay. Checked the compact desktop controls at 390 pixels.

After a Linux restart with the fixture offline, observed a saved position of 0:09 advance to 0:12 after pressing Play. On the Android emulator, set Wi-Fi to 256 kbps, disabled Wi-Fi and checked requests for uncached tracks. The fixture received 256 kbps on Wi-Fi and 128 kbps on cellular for both playback and prefetch. Confirmed 1 GB and the bitrate selections persisted after restart. The fixture serves a fixed tone and checks request parameters only.

On Linux, checked the three-column Library grid at 1180 pixels and the two-column artist grid at 360 pixels. Expanded a four-line biography, checked 2025 before 2023 and started playback from the second cover.

On the Android emulator, held a favorite to open its options, dragged the sheet down, swiped right on a track, expanded the mini-player, switched tracks by swiping the artwork and collapsed the player by pulling it down.

On Android API 37, a vertical swipe starting on Made for you stayed trapped before the fix. Repeated the same gesture after the fix and verified that Home scrolled. Checked vertical scrolling from Search filters and horizontal scrolling within Recently played.

On Android, expanded album notes and played the album. Selected track four, then track two and confirmed the album sequence stayed intact. Swiped left to remove an upcoming row and restored it with Undo. Repeated with a previous row.

Checked quick play from the personalized mix and Daily Mix on Linux. Both started playback without navigating away from Home.

On Android, enabled automatic favorites on cellular. Four tracks waited for Wi-Fi. Canceled one, paused the queue and restarted on Wi-Fi. The other three remained paused and requested 320 kbps after resuming. Enabled 128 kbps mobile downloads and starred a new song. The fixture received a 128 kbps request. Downloading a playlist then requested only its missing tracks. After installing the updated APK with the fixture offline, all eight saved tracks were visible and Media3 played a download. Rust tests check in-flight cancellation, retry and independence from lower-quality cached audio.

Started an instant mix on the API 37 emulator and verified the selected song played first, followed by six recommendations. Checked the queue hearts. Tapped the Android notification heart on a paused track. Observed unstar, then star on the fixture and verified the heart changed in the notification, Home and mini-player.

## Still to validate

- Physical ARM64 device with the screen locked on a long drive, Bluetooth changes, audio focus interruptions, Data Saver, intermittent packet loss and low storage. The emulator outage disconnected a local server. It did not reproduce a moving cellular connection.
- Real Navidrome with and without AudioMuse-AI, actual NaviBeat metadata, server transcoding preferences and a second Subsonic implementation. Test short bodies, unsupported codecs, large playlists and changed passwords.
- macOS and Windows playback and credential stores. Linux RPM installation on a fresh machine. Release signing and store distribution are outside this development build.

## Emulator observation

One launch immediately after replacing the running APK exited with a native destroyed-mutex error. Relaunch and three subsequent cold starts succeeded. The cause remains unconfirmed.

On Android API 37, opened Albums from the Library preview arrow, chose Oldest first and three columns, force-stopped the app and verified both settings after restart. Checked the Favorites grid, downloaded all four fixture favorites, disconnected the fixture and started playback from the two-column Downloads grid. On Linux, changed playlist sorting with the keyboard and verified the three-column playlist grid persisted across a switch to the two-column Artists page. Verified the debug APK signature, RPM digests and artifact checksums.

## Subsonic error handling

The frozen offline pnpm install, formatting checks, lint, Vite build, 26 TypeScript tests and 14 Rust tests passed. A loopback server returned malformed JSON and then went offline. The Rust test verified retained causes and sanitized IPC errors. TypeScript tests verified cached refresh suppression, visible request failures and a safe fallback for unexpected errors. This pass did not exercise a live WebView or physical device.

## Frontend layers and Rust module split

Formatting, lint, the Vite production build, 26 TypeScript tests and 14 Rust tests passed. Ten isolated TypeScript and Svelte import cases checked that lint permits local and lower-layer public imports and rejects upward, sibling and private imports.

Offscreen WebKitGTK at 360 and 1180 pixels exercised sign-in, track selection, opening track options and the queue, and Ctrl+K search. The narrow check also collapsed the player. Tauri IPC and audio playback were simulated. This pass did not exercise Android or a live server.
