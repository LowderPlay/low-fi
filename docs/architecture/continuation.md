# Track continuation

Both playback paths call the Rust coordinator in `src-tauri/src/continuation/`. A single track, instant mix, album, playlist, Favorites, Downloads, shuffle and manual queue differ in their initial order and source. After that, all use the same refill path.

## Engines

The registry in `engine.rs` supplies stable IDs, labels, refill limits, a seed selector and a pure choice function. Settings reads the registry through the playback command. The device saves the selected ID per account and resolves absent or unknown values to Personalized. Switching cancels discovery and retains committed entries. An additional engine can register a policy without adding branches to either player.

Classic follows the last playable seed, keeps server order, requests 25 matches for an instant mix and otherwise appends up to eight songs at two playable entries ahead. Personalized builds toward five choices one at a time. Each unplayed choice provides transition context for its successor. Positive listening context comes from played songs. Skipping early suppresses that track, and a skip or manual addition can replace uncommitted suggestions. Reordering protects the edited sequence.

The player stores the skip threshold per account on this device and sends it as `skipSeconds` with playback configuration. Rust accepts 1–120 seconds and defaults to 15 when omitted. Both player loads and native advances compare the time heard against the current threshold. A skip below it suppresses the track. A skip at or above it counts as enjoyed. Natural finishes with positive listening time still qualify, including short songs. Changing the setting leaves existing suggestions and past feedback intact.

Personalized prefers sonic matches, then artist or genre matches, then the wider library. Within a group it combines the predecessor, the three most recently enjoyed songs, the original selection, affinity and freshness. Anchor weight shifts toward recent context over ten listens. Favorites, favorite artists, play counts and owned NaviBeat playlist membership affect affinity. Similarity scores use the [OpenSubsonic response](https://opensubsonic.github.io/docs/endpoints/getsonicsimilartracks/) with a rank fallback. The adapter checks advertised sonic support before trying ordinary Subsonic similarity. Discovery limits parallel seed lookups to two and caches matches in the account session.

NaviBeat membership is refreshed asynchronously. Both listing and detail must match the signed-in owner and carry a valid six-field [NaviBeat marker](https://github.com/nenadjokic/navibeat-mixes#how-clients-can-recognise-these-playlists). The cache key includes the playlist, marker and change timestamp. No external profile or additional login is required.

## Session and synchronization

The player supplies the full ordered queue, known songs, favorites, exclusions and playback preferences. Explicit occurrences keep their keys, even when two songs share an ID. Generated occurrences get new keys. The UI applies pure TypeScript ordering operations, then submits edits with the observed revision and previous upcoming keys. If playback advanced, Rust preserves the native cursor, drops played entries from the edit and merges new suggestions. Discovery checks the revision again before appending.

Rust writes the account checkpoint via temporary file and rename. Once more than 192 history entries accumulate, it moves older groups of 128 to account-local files. A read reconstructs the queue and changes the IndexedDB snapshot by replacement, avoiding duplicate advances. Superseded pages are pruned on replacement or edit. Existing IndexedDB queues remain usable without a checkpoint. Stopping the process requires a manual resume.

## Background playback

The initial handoff includes local media URLs and a playback run ID. Media3 sends transitions, network state, actual listening time, playback intent and errors to the registered track's private loopback endpoint. The adapter rejects browser origins, missing native headers, mismatched tracks, stale runs and repeated event sequences. Rust returns playable occurrences and local URLs. Media3 replaces only a changed upcoming window and retains a bounded history for native Previous. No WebView timer drives this exchange.

Media3 applies each playable window immediately. Android publishes the first queue revision after a transition to the WebView immediately. During refill, the first unpublished change starts a 600 ms timer for the latest revision. Completion, pause or a failed exchange flushes pending changes. Playback controls and error events bypass this timer.

During stable Android playback with upcoming tracks, two out of three ten-second requests include the known queue revision as `checkpoint`. Rust validates the occurrence, records progress and can return just the revision. The third request refreshes the playback window, recommendations and prefetch. Player and network changes trigger full requests. A stale revision, failure, transition or pending recovery also forces the full response. Empty windows and incomplete refills keep their shorter retry intervals.

The Tauri event loop keeps the account session alive on Android activity destruction. On a new activity request it attaches a new window. Reopening the same account reconnects to the existing session and reads the native cursor. Sign-out stops playback and drops the session. Desktop uses the same coordinator through Tauri while the HTML player is open.

The playback window is independent of audio prefetch. Cache policy and cellular quality apply on every native refresh. Network failure temporarily restricts playback to complete local copies, leaving unreachable requests pending. When discovery stalls near exhaustion, a local fallback can take over. Recency restrictions relax for small libraries. A sole eligible track can repeat with a new occurrence. With no playable track, the service waits and retries while playback is requested. The UI also offers Retry.

## Octo-Fiesta

For accounts advertising Octo-Fiesta v1, Personalized combines sonic matches for a library transition with song radio. External seeds use song radio alone. Secondary seeds reuse cached results and need at most one new source each. Classic and other servers retain the sonic-first lookup. The account shares two request slots across preview and refill. Discovery has a three-second deadline. With no playable successor it allows the other source up to 100 ms after a usable result arrives. Successful responses, including empty Octo-Fiesta lists, are cached independently. A failed or canceled request leaves its source open for retry.

The checkpoint keeps the last three enjoyed tracks plus the latest enjoyed library and external tracks if they fall outside that window. Unknown origins only qualify for the three recent slots. A newer positive listen replaces the older example from its source once it leaves the window. An early skip removes that ID from the source context. A fresh queue starts over.

Personalized reuses cached neighbors for these tracks and pools their evidence within the existing recent-listening weight. A retained track already serving as the transition or anchor gets no additional weight. Only the three recent tracks supply recent artist affinity. Each seed ID is looked up once per source. With no listening history from the other source, discovery still depends on what the server returns.

Each seed contributes its strongest eligible evidence for a recording. Radio starts at 0.95 and decreases with position. Recording groups require a shared recording MusicBrainz ID or ISRC, positive durations within two seconds, compatible version labels and no conflicting recording IDs. Explicit occurrences block matching suggestions. Recent plays and skips apply across confirmed copies. A complete device copy of either origin can qualify offline. The eligible library representative carries the group's evidence. Different recordings compete in the existing relevance tiers. Within the winning tier a library song wins if it trails by at most 0.02 after affinity and diversity adjustments. External tracks with unknown play counts receive half the freshness bonus. A reported zero still earns the full bonus.

Home ranks only direct matches in a temporary plan using the same evidence and catalog, without changing the playback cursor, history or revision. The media URL, favorites, play reports, occurrence keys and prefetch window continue to use the selected track's original ID and existing policies.
