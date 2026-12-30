# Playback and storage

Low-fi uses one active server and username. The Tauri session validates login with a Subsonic ping and exposes a fixed set of library requests. A saved login uses Android Keystore-backed encryption or the desktop credential store. The password stays out of browser storage. Disabling Remember me still allows opening saved music and metadata locally. Sign out removes the active profile and its saved login. Local music and metadata stay on this device for the next sign-in to that account.

The Svelte controller persists catalog snapshots, opened collections, lyrics, ordered queue occurrences and elapsed time in IndexedDB. IDs for queue occurrences distinguish multiple copies of a song. Previous, current and upcoming rows are separate. Offline advance skips unplayable entries while retaining their position among upcoming songs. Reconnection updates availability without fetching a replacement queue.

During active Android playback the controller groups incoming queue snapshots into a single IndexedDB write up to 600 ms after the first update. Edits, pause and hiding the page save the latest state immediately. Rust maintains its own playback checkpoint throughout.

Covers and adaptive accents share the same artwork request by cover ID. A failed ID is skipped across queue refreshes, allowing the artist portrait when enabled. Reconnection or a new session clears failures. A late image error from a previous session cannot invalidate a new request.

Rust owns network requests and media storage. The Subsonic adapter lives in `src-tauri/src/server/`. The `media` module owns transfers and cache policy, and `media/proxy.rs` serves loopback requests. It binds a loopback listener on an ephemeral port with a random session path. Artwork and track URLs contain no upstream credentials. The proxy shares in-flight transfers between readers, streams incrementally and supports byte ranges. Only completed transfers move from temporary paths into cache or downloads. Both request MP3 streams. The server may choose an alternate supported response. A pin keeps the file outside the temporary budget. Removing a pin removes its local file across playlists.

Each Rust media store indexes completed audio filenames in memory by their existing track digest. Separate sets track cached and permanent copies. A download takes precedence and removing it can reveal a cached copy. Transfers publish changes only after the final rename. Promotion, deletion and eviction update the sets under the same lock as file changes. Opening an account builds the index. Returning to a visible WebView reconciles it from disk, preserving the previous index if either directory scan fails.

The account-scoped `media-changed` Tauri event prompts a status lookup. The player batches bursts for 50 ms, refreshes when new tracks enter the catalog and discards stale responses. The player saves the queue on edits, track changes, pause, seek and hide. It skips unchanged snapshots and retries a failed write on the next save. Desktop also saves after ten seconds of position movement. Android retains its native position checkpoints while the WebView sleeps. Playback continuation uses the same in-memory index independently of the WebView.

The temporary budget starts at 512 MB and includes completed audio and artwork. While playing, prefetch selects two missing upcoming tracks, skipping existing local copies. Settings allows zero, one or two on Android cellular connections. This setting governs Low-fi prefetch. Normal player buffering can still consume mobile data. Cache cleanup prefers older files and protects upcoming items where possible.

On Android a Media3 service owns audio focus, media controls, playback and automatic advance. Kotlin requests a rolling window of up to 40 upcoming occurrences directly from the Rust [continuation coordinator](continuation.md). The service can replenish the queue, switch network policy and prefetch with no activity or WebView. Android can still stop the process. Desktop uses an HTML audio element, system media controls where available and the same Rust engine and proxy. On resume, desktop waits for playback to start before seeking and ignores startup time updates until the seek is issued.

The Home view combines server playlists, similarity results, favorites, recently added or played albums and a library shuffle. Search merges server results with known local metadata. It does not mirror a whole library. A complete audio file is necessary for offline playback. Having a cached track list or recommendation alone does not provide audio.

Settings → Playback → Mix engine selects Personalized or Classic per account. Both engines preserve explicit order, handle incomplete local libraries and apply to instant mixes and ordinary queues. Skipping and reordering are independent of whether the listener sends plays to their server.

Downloads shows completed manual and automatic downloads. Playback cache is managed internally. Temporary copies are playable offline and are never listed as downloads.

Settings → Streaming → Cache limit controls a 128 MB to 8 GB temporary budget. Android selects a bitrate cap using the active network transport, with 128 kbps on mobile data and the server default on Wi-Fi. Desktop uses the Wi-Fi and wired preference. The Rust proxy sends maxBitRate for new streams and prefetch requests when a cap is set. Existing files and in-flight transfers keep their quality. A manual offline save of a completed temporary copy retains its existing encoding.

## Player activity

Media3 controller changes, queue revisions, favorites and pending plays notify the Android WebView through `lowfi-state`. Reads that overlap collapse into one follow-up. The visible progress indicator extrapolates from the last native position, speed and monotonic time. The UI stops the progress timer when paused or hidden and reads fresh state on return. Desktop still coordinates HTML audio independently.

The WebView listens for connectivity changes and Subsonic connection failures. Healthy sessions send no periodic health probes. While disconnected from the server with a visible page and network available, retries start after two seconds and double to a one-minute cap. A recovered connection refreshes the library and retries downloads. A server outage with no change in device connectivity is detected on the next failed request.

## Permanent downloads

Settings → Downloads controls the active account’s permanent transfers. Favorites are opt-in. The queue merges explicit requests with eligible favorites, deduplicates by song ID and skips completed downloads. Explicit requests take priority. Canceling a favorite or deleting its download excludes it from automatic saving. A new manual request or removing and re-adding the favorite in Low-fi clears that exclusion. Unstarring a song or disabling the feature preserves completed files.

IndexedDB stores the requested tracks, exclusions, preferences and pause state under the server and user key. The controller runs one download at a time while the app is active. Failed items can be retried individually. A reconnect retries outstanding work. Closing the app or suspending the Android WebView can interrupt processing. Incomplete transfers restart from the beginning.

Wi-Fi and wired downloads use the server default unless capped. Mobile downloads are disabled by default on Android. Choosing a mobile bitrate or Server default enables them. Default network changes notify Media3 and the WebView. An active transfer can still check transport while the view is hidden. The controller cancels an active request when it detects a disallowed network or changed quality. A suspended WebView can delay detection. Desktop uses the Wi-Fi and wired preference.

Permanent transfers have separate jobs from streams and prefetch, so a lower-bitrate playback copy cannot replace a requested download. Rust validates responses and renames complete files atomically. Cancellation drops the network request and removes the partial file. Download settings never change playback cache quality.

## Android favorites

The Android Media3 service attaches a heart to the current track. It sends a native PUT or DELETE to the session’s loopback endpoint for the registered song. Rust resolves the song ID and calls star or unstar with the active account. The service updates the icon after server confirmation and increments a revision that the UI checks on notification or resume. In-app changes send the updated set of favorites to the service. An offline toggle reports a failure and keeps the existing state.

The Tauri `api` command returns failures with a `kind` and a user-facing `message`. Rust retains transport and decoding causes until the IPC boundary and strips signed request URLs from network errors. During Home refresh, a cached catalog suppresses `connection` notices. Other `request` failures stay visible regardless of message wording.

## Now playing

Settings → Playback → Now playing is stored per account. On first use it follows the existing scrobbling preference, defaulting to on. The two switches are independent after that.

The Rust playback coordinator checks the active run, sequence and queue occurrence before announcing a song. Android sends Media3’s actual playing state separately from play intent, so buffering can trigger queue refill without announcing a track. Desktop reports HTML audio readiness. The coordinator sends [Subsonic scrobble](https://opensubsonic.netlify.app/docs/endpoints/scrobble/) with `submission=false` and no timestamp in a separate task. Periodic updates and buffering within the same occurrence do not repeat it.

Pausing, losing connectivity, disabling sharing or changing tracks cancels the local announcement task. Resuming or reconnecting can announce the current song again. Reports are best effort and never queued for offline replay. The API has no pause or stop event. The server expires its own listing.

## Scrobbling

Settings → Playback → Scrobble plays is on by default per server and username. A known-duration track qualifies after half its duration or four minutes, whichever comes first. The client sends a Subsonic [scrobble](https://opensubsonic.github.io/docs/endpoints/scrobble/) submission with the song ID and original start time in Unix milliseconds. A server may forward plays to services configured there.

Desktop uses the HTML audio element's played ranges, excluding seek gaps and counting overlapping ranges only once. The desktop pending list and last qualified occurrence are in account-specific local storage. Media3 measures elapsed time only while playing, using a timer and player events on the service looper. It records qualified occurrences in account-specific SharedPreferences even with a suspended WebView. Resuming the same qualified occurrence does not generate another submission. Distinct queued copies count independently. Partial listening time is not retained across process restarts.

Android notifies the player when a play qualifies. It also checks on resume and drains pending plays after acknowledgement. Desktop checks during playback coordination. The player sends one at a time through Rust and acknowledges the occurrence after success. Rust checks the active account and sends only approved parameters. A missing track (Subsonic error 70) is skipped. Other failures back off for a minute. Playback never waits for delivery. Offline submissions resume with the account online and the UI active. Delivery is best effort. A lost response after server acceptance can cause a repeat submission.

Turning off scrobbling discards pending plays and stops collection for that account. It cannot retract a request already sent. Scrobbling is independent of queue ordering and instant mix generation.
