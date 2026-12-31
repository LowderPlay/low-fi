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

## Scrobbling

- Oxfmt, rustfmt, Oxlint, layer checks, svelte-check and Clippy passed. All 30 TypeScript and 15 Rust tests passed. Coverage includes disjoint played ranges, threshold timing, duplicate occurrences, account isolation, retries, opt-out, signed server requests, original timestamps and missing tracks.
- Built the x86-64 Android debug APK. On the API 37 emulator, played the local 20-second fixture and observed one submission for the first song. Removed the ADB reverse mapping with the app backgrounded and saw the next qualified play in local storage. After reconnecting and foregrounding the app the server received the pending play.
- Verified that the setting explanation wraps on a phone. Shift+Tab and Space toggled the checkbox. Force-stopping and reopening the app preserved the disabled choice. Playback passed 16 seconds without a new submission or queued play.
- Desktop playback accounting was initially tested with synthetic played ranges. The following continuation pass also exercised the Linux player.

## Background continuation

Used the [accelerated fixture](../../tests/README.md) with one-second tones and 15 unique songs. These results cover queue behavior. The synthetic scores cannot establish whether a real library sounds better.

- Oxfmt, rustfmt, Oxlint, layer checks, svelte-check and Clippy passed. All 27 TypeScript and 27 Rust tests passed. The former TypeScript continuation tests moved to the Rust playback suite. Linux debug and Android arm64 and x86-64 debug builds succeeded. Installed the final APK on the emulator and resumed the saved queue.
- On the API 37 emulator, Roadside played through its 45 explicit occurrences, including duplicate songs, then continued into generated music. Android logged activity destruction before the end of the playlist. The first attempt to reopen left an empty window. After handling the new activity request, reopening attached to the same process and kept audio running.
- With Classic active, removed the activity from Recents, disabled both network transports and turned the screen off. The queue history grew from 112 to 170 occurrences with local audio. Android reported no default network. After reconnection the UI and Media3 agreed on the current song.
- Started a Personalized instant mix from Slow Motion. After activity destruction, the screen-off checkpoint advanced from one past occurrence to 44 distinct past keys covering all 15 songs, with five upcoming choices. Reopening kept the same process. Pausing showed High Water in the UI, Media3 and Rust checkpoint.
- On Linux, played Favorites through HTML audio against the fixture in a private virtual X display. Playback continued into Autoplay. Changed Personalized to Classic with the keyboard while the player was active, then confirmed advancement and a Classic tail. Tab and Space changed scrobbling separately.
- Rust tests drive 201 loopback events per engine without UI refills and restore the checkpoint including paged history. Separate tests exercise 55 events per engine across eight initial queue shapes, offline waiting and rotation, reconnect, ownership checks, favorites, fallback, cancellation, stale events, explicit edits and an additional test engine.
- Still unverified on a physical Android device are overnight endurance, power and memory measurements, calls and audio focus interruptions. No personal Navidrome, AudioMuse-AI or NaviBeat deployment was available. A process kill or force-stop interrupts audio.

## Home preferences, artwork and queue gestures

- Oxfmt, rustfmt, Oxlint, layer checks, svelte-check and Clippy passed. All 28 TypeScript and 27 Rust tests passed. Shuffle tests cover unseen tracks, duplicate batches, stable order and a rejected request.
- Built and ran the x86-64 Android debug APK on the API 37 emulator. Checked paging Favorites in both directions, sizing Playlists to two rows and swiping through to the fifth playlist. Vertical scrolling reached Library shuffle. Its final page triggered one further random request without duplicating fixture tracks.
- Confirmed the artist photo for both absent and unreadable cover art. Turning the option off restored disc icons. Reopening kept the settings, with the enabled Based on card first and generated playlists still available when disabled. An immediate force-stop within a fraction of a second of changing the checkbox lost the last change. A later restart retained it.
- Swiped left from the options area of an upcoming track and saw the removal and Undo prompt. The playing row stayed in place. Tested desktop playlist paging with the keyboard on a Linux debug build. Physical touch hardware and a live Navidrome library remain untested.

## Settings navigation and player gestures

- Oxfmt, rustfmt, Oxlint, layer checks, svelte-check and Clippy passed. All 28 TypeScript and 27 Rust tests passed. Linux and x86-64 Android debug builds succeeded.
- On the API 37 emulator, opened all six settings categories. Tapping the collapsed artist text opened Player. Tested upward swipes from the mini-player to Player and from the cover to Queue. A first swipe after restart needed a retry. Repeated the two gestures successfully. Short motion stayed on Player, seeking changed position, horizontal swiping advanced playback and swiping in Lyrics stayed in Lyrics.
- On Linux, reached Playback from Settings with Tab and Enter, selected Classic and toggled Scrobble plays using the keyboard. Physical Android gestures remain unverified.

## Automatic paging and Now playing

- Oxfmt, rustfmt, Oxlint, layer checks, svelte-check and Clippy passed. All 28 TypeScript and 28 Rust tests passed. Built Linux and Android x86-64 debug versions.
- On the API 37 emulator, scrolled the large fixture’s 133 artists in list view and 134 albums in the two-column grid to their final entries without tapping Show more.
- The fixture received Now playing for Slow Motion and then All That Remains with Android asleep. Media3 showed All That Remains. On Linux, disabled Now playing and advanced to All That Remains. Its qualifying scrobble arrived without a live announcement.
- The Rust loopback test verifies request parameters, suppression while buffering, paused, offline and disabled, duplicate ticks, server rejection and re-enabling sharing. Live Navidrome display and expiration behavior remain unverified.

## Artist date sorting

- Verified Recently added and First added via keyboard on Linux. At 340 pixels wide, switched between a list and a two-column grid. The artist with the first and last album additions stayed first in ascending order and last in descending order.
- Tests cover saved preferences, artist timestamps, shared credits, track-only artists, missing and malformed dates, and preserving Favorites order. All 29 TypeScript and 28 Rust tests passed along with formatting and lint checks.

## Local storage load, 2026-12-30

The [release storage benchmark](storage-load.md) passed for 100 to 50,000 local files, including overlapping status checks and preservation of downloads during cache clearing. The four-second polling comparison measured process CPU on Linux. No battery-powered device was available.

Formatting, lint, layer checks, svelte-check and Clippy passed. All 29 TypeScript and 28 regular Rust tests passed. The opt-in load test ran separately.

### Indexed availability follow-up

Both release runs passed with four worker threads per burst. See the [paired comparison](storage-load.md#indexed-storage-and-event-notifications). Formatting and lint passed, including type, layer and Clippy checks. All 29 TypeScript and 29 regular Rust tests passed. Rust coverage includes notification timing, promotion, eviction, download removal with a cached fallback and recovery after a failed rescan.

A separate Node smoke check with mocked Tauri callbacks and Svelte state verified that 20 notifications triggered one request, a late response could not overwrite a newer result and switching accounts discarded the old response. No physical Android or full WebView test was run.

## Android playback activity, 2026-12-30

The [Android activity comparison](android-power.md) covers the indexed baseline and event-driven update on an API 37 x86-64 emulator. Built both debug APKs. Checked native pause and play, scrobbling, track advance with the activity hidden and the correct song on return. Removed the fixture's reverse mapping while Android was still connected. Search showed Offline and local matches. Restoring the mapping produced a recovery ping, library refresh and remote search without manual intervention.

A Node smoke test with simulated native state, clock and IndexedDB confirmed progress between events, no repeat writes on unchanged pause, hidden read suppression and resynchronization on return. All 29 TypeScript and 30 regular Rust tests passed. Both opt-in release benchmarks passed separately. Formatting, lint, layers, type checks and Clippy passed. Physical phone power consumption and real mobile transport switching remain unmeasured.

### Transition profiling

Ran three 60-second trials per build and two isolated diagnostic variants on the API 37 emulator. All eight runs advanced through the same three transitions. See [CPU use during Android track changes](track-transitions.md) for results, outliers and limitations. No production changes were made for this investigation.

### Transition fixes, 2026-12-30

Built the x86-64 debug APK and repeated the [transition benchmark](track-transitions.md#follow-up-with-the-fixes) with one pre-fix control and three updated runs. Android media-session play and pause took effect by the 400 ms checks. With Wi-Fi and mobile data disabled, Second Nature advanced to In Transit. After reconnect, Home showed In Transit paused and the fixture logged one new request for the missing cover. Seeking from 5 to 14 seconds while paused produced 14.2 seconds in Media3 and 0:14 in the player.

A temporary Node smoke check with simulated native responses and IndexedDB verified artist fallback, reconnect, stale artwork errors, one write for three rapid revisions and an immediate pause write without a delayed duplicate. All 29 TypeScript and 30 regular Rust tests passed. Formatting, lint, layers, type checks, Clippy and fixture syntax passed.

Both opt-in release benchmarks passed. Across 600 ticks the full and lightweight checkpoint schedules serialized 4,071,000 and 1,362,600 bytes in 49.54 and 16.81 ms respectively. With 50,000 files, median lookup times were 0.025 ms for 100 IDs and 18.895 ms for all IDs. Four concurrent full requests finished in 39.513 ms at the median. Over 32 seconds, the idle listener used 0.098 ms process CPU and eight full reads used 159.255 ms. These host checks overlapped emulator testing.

## Octo-Fiesta recommendations and track labels

The pre-change Rust continuation suite passed 14 tests with the load benchmark ignored. After implementation, `pnpm format`, `pnpm format:check`, `pnpm lint`, `pnpm build`, `pnpm test` (30 passed) and `cargo test --manifest-path src-tauri/Cargo.toml` (37 passed, two release benchmarks ignored) passed.

Using the same fictional seed and empty history, the ordinary sonic-only path chose `library`. With Octo-Fiesta v1 the same `far` seed chose `ext-ytmusic-song-night-drive`. Home preview and instant mix agreed. Counts below cover each preview and its first refill together, sharing the cache.

| Seed | Sonic calls | Radio calls | First selection |
| --- | ---: | ---: | --- |
| both | 1 | 1 | `library` with the stronger evidence of its external copy |
| close | 1 | 1 | `library` at a 0.0493 deficit |
| far | 1 | 1 | `ext-ytmusic-song-night-drive` at a 0.0507 lead |
| empty | 1 | 1 | `library` |

Across two urgent starts a stalled radio caused two radio attempts and one sonic lookup, selecting `library` twice. A stalled sonic lookup reversed the counts and selected `ext-ytmusic-song-night-drive` twice. A manual edit during both requests returned only the inserted occurrence. Skipping the duplicate selected Night Drive. Live, remix, longer and unidentified versions remained separate. Classic and the ordinary server made zero supplementary radio calls.

The native loopback and desktop commands produced the same two successors after a playlist, one external followed by one library track. The external seed used one radio call and zero sonic calls. A saved queue without origin metadata gained labels after search, retained repeated occurrence keys through offline advance and kept the unavailable request pending.

With mocked Tauri responses in the production frontend, Chromium at 320, 360 and 1180 pixels exposed “External track, YouTube Music” and “Favorite” in the accessibility tree. The long title truncated without overlapping either icon or the download control. Keyboard checks opened track actions, focused Play next and expanded the player.

Built the x86-64 debug APK with Android Studio's JDK 25. On the API 37 emulator at 360 dp, used `--octo --fast` to search for, favorite, download and play `ext-ytmusic-song-night-drive`. The first successors were `s8`, `s2`, `s3`, `s0` and `s1`. After removing the activity from Recents and locking the screen, checkpoints advanced from 22 past occurrences to 26 and then 30. Each had five upcoming tracks. The last history contained 26 library and four external plays. Media3 showed active playback.

The first build truncated the provider in track actions. Rebuilt with the provider alone on that line. With the reverse mapping removed and Wi-Fi and cellular disabled, reopened the saved queue, found Night Drive offline and verified the complete “YouTube Music” text. Play next followed by Skip played the downloaded selection with its globe and heart. Offline advance continued. A physical phone, TalkBack speech and a deployed Octo-Fiesta server remain untested.

### Personalized scoring adjustment

Raised first-place radio relevance from 0.90 to 0.95, assigned half freshness to unknown external play counts and reduced the library margin from 0.05 to 0.02. The earlier 0.826 sonic match now loses to `ext-ytmusic-song-night-drive` with a reported zero plays. Home preview and instant mix agreed in every case below, with one sonic and one radio request per seed across both paths.

| External play count | Library sonic score | Selected ID |
| --- | ---: | --- |
| 0 | 0.921 | `library` |
| 0 | 0.919 | `ext-ytmusic-song-night-drive` |
| Unknown | 0.871 | `library` |
| Unknown | 0.869 | `ext-ytmusic-song-night-drive` |

These comparisons use an empty history and equal affinity. The thresholds change with context. Formatting, format checks, lint, 30 frontend tests and 37 Rust tests passed. Two release benchmarks were ignored. The emulator results above predate this adjustment.

### Android rerun after the scoring adjustment

Rebuilt the x86-64 debug APK and repeated the API 37 test at 360 dp with `--octo --fast`. Favorited, downloaded and started Night Drive, dismissed the activity and locked the screen. Counted completed queue occurrences by origin and suggestion status in the Personalized checkpoint. The first 30 plays again included four external tracks (13.3%). Excluding the manual start left three external recommendations out of 29 (10.3%), unchanged from the earlier sample.

The first 100 generated picks included 88 library and 12 external plays (12%). Both `ext-ytmusic-song-night-drive` and `ext-other-song-window-live` played six times as suggestions. The third external result shares a recording with library track `s8`. This small repeating fixture measures selection frequency in one session, not a typical share for a deployed server.

### Retaining both recommendation sources

The Octo-Fiesta continuation test used an explicit six-track playlist in both directions. After three newer positive listens, an earlier external seed still supplied `ext-ytmusic-song-night-drive` during a library run. An earlier library seed supplied `library` during an external run. Neither seed was the anchor or the transition. Warming the external seed took one radio request. Warming the library seed took one sonic and one radio request. Refills reused these responses without another request for either seed.

Skipping the earlier track or replacing it with a newer listen from the same source yielded `library` and `ext-other-song-weak` respectively for the library and external runs. Reopening the checkpoint with a cold cache reproduced both cross-source selections. These controlled cases test which candidates can win. The preceding 100-pick emulator sample predates this change.

Formatting, format checks and lint passed. All 30 frontend and 38 Rust tests passed, with two release benchmarks ignored.

## Scrollable player and desktop controls

- Formatting, lint including layer checks, Svelte diagnostics, Clippy and the Vite production build passed. All 30 TypeScript tests passed. Rust reported 38 passed and two ignored.
- Mounted the player in Chromium with 80 synthetic queue entries and timed lyrics at 1280 × 800, 360 × 740 and 320 × 568. Scrolling revealed the current row below the queue heading. Scrolling up revealed history. Back to player and reopening Queue restored the current row. A simulated touch swipe at 360 × 740 reached the same row. Long lyrics scrolled independently with transport visible.
- Mouse clicks hid outlines and Tab restored them. Enter opened the queue. The desktop cover occupied 80 of 92 pixels. At 900 and 1280 pixels wide, all four gaps around the cover measured 6 pixels, including the gap to the track text. Wheel input adjusted volume in both directions, respected both limits and recovered from mute. Ctrl-wheel left volume unchanged.
- These component checks used Chromium. Native Android and desktop WebViews were not exercised in this pass.

## Desktop volume wheel preference

In Chromium, mounted Playback settings and the desktop controls with the player model. Existing settings without a wheel preference defaulted to 5%. Verified keyboard selection, immediate 3% changes, persistence across reload, clamping at both limits with a 25% step and hiding the setting for an Android session. Formatting, lint and the production build passed. All 30 TypeScript tests and 38 active Rust tests passed, with two Rust tests ignored.

## Android Java toolchain

Gradle failed while configuring buildSrc because the Fedora OpenJDK 25 runtime lacked javac. Setting JAVA_HOME to Android Studio’s bundled JDK 25.0.4.1 and using the SDK and NDK from the [build instructions](build.md) produced a universal debug APK. Verified that the APK contained the Low-fi native library for both arm64-v8a and x86_64.

## Personalized skip threshold

- The Rust fixture checked both native advance and player loads. At the default, 14.9 seconds suppressed the seed and 15 seconds retained it. With a 30-second threshold, 15 seconds suppressed it and 30 seconds retained it. A five-second skip qualified at five seconds. A one-second natural finish still qualified. Changing the setting preserved the queue and revision. Rust rejected 0 and 121 seconds.
- Chromium with mocked Tauri commands at 320, 360 and 1180 pixels verified keyboard selection, persistence after reload, account isolation, Classic visibility and rollback on a rejected change. Native WebViews were not exercised for this setting.
- Formatting, format checks, lint and the production build passed. All 31 TypeScript and 39 active Rust tests passed. Two release benchmarks were ignored.

## Shared mobile mini-player

At 320 and 360 pixels wide, Chromium component checks with a simulated Android session confirmed matching bar dimensions, cover size, spacing, text and progress on Home and in the queue. Resume, Next and returning to the player from the title worked. Desktop retained one bar at 1280 pixels. Formatting, lint and the production build passed. All 31 TypeScript and 39 active Rust tests passed, with two Rust tests ignored.

## Desktop player bar credits

At 900 and 1280 pixels, Chromium component checks verified that the artist and album links invoked separate navigation callbacks, including Tab and Enter for the album. The title measured 18px and credits 14px. At 360 pixels the text stayed at 15px and 12px and tapping the credits opened the player. These checks used simulated navigation without a server.

## Made for you playlists

Formatting, layer checks, lint, svelte-check, Clippy and the Vite production build passed. All 34 TypeScript tests passed, including daily seed rotation, partial and total request failure, external priority, artist limits, play counts and independent mix switches. Rust passed 39 tests with two ignored.

Headless Chromium at 320 and 1180 pixels used simulated Tauri responses. Opened Discover Daily and verified the suggested track. The daily and current-track cards shared one preview request. Changed individual switches by keyboard, reloaded and verified that the other personal NaviBeat playlist remained visible, a shared playlist had no switch and the cached daily card required no request. Disabling every card restored Recently added and preserved the hidden playlist under Playlists. No physical device or live Octo-Fiesta server was used for this check.

## Settings version and GitHub link

Formatting, lint, production build and all 34 TypeScript tests passed. Rust passed 39 tests with two ignored. At 320 and 1180 pixels, headless Chromium displayed the configured version (0.1.0) without overflow. Activating the link with Enter sent the exact repository URL through the opener plugin’s click handler to simulated Tauri IPC. Native browser launch remains untested.

## Release packages for dev.lowderplay.lowfi

- Passed `pnpm format`, `pnpm format:check`, `pnpm lint`, 34 TypeScript tests and 39 Rust tests. Two Rust load benchmarks were ignored.
- Built the ARM64 release after explicitly excluding subdomains from both loopback exceptions. Signed with a disposable PKCS12 key and verified APK signatures v2 and v3. Android build tools reported `dev.lowderplay.lowfi`, launcher `dev.lowderplay.lowfi.MainActivity`, version 0.1.0 (1000) and only arm64-v8a. Missing and incorrect passwords failed without producing a signed package.
- Built x86-64 AppImage, RPM and DEB on Fedora 44. Queried the RPM and DEB metadata to verify version 0.1.0 and architecture.
- The package workflow passed actionlint. GitHub-hosted jobs, Windows NSIS packaging and production signing remain unverified.
- Automatic tag releases passed actionlint and a local test with a stand-in for GitHub CLI. The command received the tag, repository, generated notes option and five separate assets, including a filename with spaces. Removing any one package format stopped publication before the CLI ran. No live release was created.

## Desktop favorite toggle and scrolling player titles

In Chromium at 900 and 1280 pixels, clicking the desktop heart updated the expanded player and pressing Enter toggled it back using a simulated favorite action. At both widths and 360 pixels, overflowing titles reached the final word, reduced motion stopped scrolling, and switching to a short title left it still. Formatting, lint and the production build passed. All 34 TypeScript tests and 39 active Rust tests passed, with two Rust tests ignored.

## GitHub README screenshots

Captured the production Svelte build in Chromium with mock Tauri responses for a sample catalog, playback state, and queue. Checked Home, the expanded player, and Queue at 390 × 844 with an Android session. At 1280 × 800, opened Albums and selected the three-column layout with Enter. The captures exercise the interface only. No native device, server account, or music stream was involved.

The production build, formatting check, and lint passed. All 34 TypeScript tests and 39 active Rust tests passed. Two Rust tests were ignored.

## Release runner setup

The first v0.1.0 run failed on all three platforms when setup-node tried to use pnpm before installation. Disabled automatic package manager caching in setup-node. Actionlint, formatting, lint, 34 TypeScript tests and 39 Rust tests passed locally. Two Rust benchmarks were ignored.
