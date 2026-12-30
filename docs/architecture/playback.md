# Playback and storage

Low-fi uses one active server and username. The Tauri session validates login with a Subsonic ping and exposes a fixed set of library requests. A saved login uses Android Keystore-backed encryption or the desktop credential store. The password stays out of browser storage. Disabling Remember me still allows opening saved music and metadata locally. Sign out removes the active profile and its saved login. Local music and metadata stay on this device for the next sign-in to that account.

The Svelte controller persists catalog snapshots, opened collections, lyrics, ordered queue occurrences and elapsed time in IndexedDB. IDs for queue occurrences distinguish multiple copies of a song. Previous, current and upcoming rows are separate. Offline advance skips unplayable entries while retaining their position among upcoming songs. Reconnection updates availability without fetching a replacement queue.

Rust owns network requests and media storage. The Subsonic adapter lives in `src-tauri/src/server/`. The `media` module owns transfers and cache policy, and `media/proxy.rs` serves loopback requests. It binds a loopback listener on an ephemeral port with a random session path. Artwork and track URLs contain no upstream credentials. The proxy shares in-flight transfers between readers, streams incrementally and supports byte ranges. Only completed transfers move from temporary paths into cache or downloads. Both request MP3 streams. The server may choose an alternate supported response. A pin keeps the file outside the temporary budget. Removing a pin removes its local file across playlists.

The temporary budget starts at 512 MB and includes completed audio and artwork. While playing, prefetch selects two missing upcoming tracks, skipping existing local copies. Settings allows zero, one or two on Android cellular connections. This setting governs Low-fi prefetch. Normal player buffering can still consume mobile data. Cache cleanup prefers older files and protects upcoming items where possible.

On Android a Media3 service owns audio focus, media controls, playback and automatic advance. The UI supplies up to 40 upcoming occurrences at a time and reconciles with the service while active. WebView suspension can delay queue replenishment, prefetch changes and saving the latest position. Desktop uses an HTML audio element, system media controls where available and the same Rust proxy. When resuming a saved queue, wait for playback to start before seeking and ignore startup time updates until the seek is issued.

The Home view combines server playlists, similarity results, favorites, recently added or played albums and a library shuffle. Search merges server results with known local metadata. It does not mirror a whole library. A complete audio file is necessary for offline playback. Having a cached track list or recommendation alone does not provide audio.

When at most two playable songs remain ahead, use the last playable song as the recommendation seed. Append up to eight choices, preferring tracks outside the last 30 plays. Fall back to random server tracks and the known library. Offline, use only completed local files. A single playable track can repeat. Explicit additions go ahead of the generated tail. If Android suspends the WebView long enough for Media3 to exhaust its batch, the service can replay the last track until the WebView resumes.

Downloads shows completed manual and automatic downloads. Playback cache is managed internally. Temporary copies are playable offline and are never listed as downloads.

Settings → Playback cache controls a 128 MB to 8 GB temporary budget. Android selects a bitrate cap using the active network transport, with 128 kbps on mobile data and the server default on Wi-Fi. Desktop uses the Wi-Fi and wired preference. The Rust proxy sends maxBitRate for new streams and prefetch requests when a cap is set. Existing files and in-flight transfers keep their quality. A manual offline save of a completed temporary copy retains its existing encoding.

## Permanent downloads

Settings → Download settings controls the active account’s permanent transfers. Favorites are opt-in. The queue merges explicit requests with eligible favorites, deduplicates by song ID and skips completed downloads. Explicit requests take priority. Canceling a favorite or deleting its download excludes it from automatic saving. A new manual request or removing and re-adding the favorite in Low-fi clears that exclusion. Unstarring a song or disabling the feature preserves completed files.

IndexedDB stores the requested tracks, exclusions, preferences and pause state under the server and user key. The controller runs one download at a time while the app is active. Failed items can be retried individually. A reconnect retries outstanding work. Closing the app or suspending the Android WebView can interrupt processing. Incomplete transfers restart from the beginning.

Wi-Fi and wired downloads use the server default unless capped. Mobile downloads are disabled by default on Android. Choosing a mobile bitrate or Server default enables them. Network detection uses the Android media state poll. The controller cancels an active request when it detects a disallowed network or changed quality. A suspended WebView can delay detection. Desktop uses the Wi-Fi and wired preference.

Permanent transfers have separate jobs from streams and prefetch, so a lower-bitrate playback copy cannot replace a requested download. Rust validates responses and renames complete files atomically. Cancellation drops the network request and removes the partial file. Download settings never change playback cache quality.

## Android favorites

The Android Media3 service attaches a heart to the current track. It sends a native PUT or DELETE to the session’s loopback endpoint for the registered song. Rust resolves the song ID and calls star or unstar with the active account. The service updates the icon after server confirmation and increments a revision that the UI checks when polling resumes. In-app changes send the updated set of favorites to the service. An offline toggle reports a failure and keeps the existing state.

The Tauri `api` command returns failures with a `kind` and a user-facing `message`. Rust retains transport and decoding causes until the IPC boundary and strips signed request URLs from network errors. During Home refresh, a cached catalog suppresses `connection` notices. Other `request` failures stay visible regardless of message wording.
