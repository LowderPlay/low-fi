# Personalized track continuation

Implementation and release checklist. See [architecture](../architecture/continuation.md) for the shipped code and [validation](validation.md) for test coverage and remaining device checks. Keep the existing Play and Start instant mix actions. An explicit selection starts immediately. Albums and playlists keep their full order. Both paths use the selected engine for the music that follows. NaviBeat playlists remain separate listening choices.

**Release requirement.** On Android, playback must keep advancing with the screen locked and the WebView suspended or destroyed, as long as the playback service can run and playable music exists. This applies to both engines, online and offline, whether playback starts from a single track, instant mix, album, playlist, favorites, downloads, shuffle, an edited queue or a restored session. No mode may depend on reopening the UI to get the next batch. Desktop keeps HTML audio and uses the same Rust recommendation engines.

## 1. Establish background playback ownership

First prove that Media3 can request a second batch with the activity destroyed. Verify the lifetime of the existing Rust loopback server and authenticated session. If either ends with the activity, move its lifetime to the playback service before building ranking. Test suspension and activity destruction separately from process death. After process death restore the last checkpoint on resume. A force-stop ends playback.

| Owner | Responsibility |
| --- | --- |
| Rust continuation coordinator | Own the active playback plan, full remaining explicit order, generated tail, listening context, engine selection and refill work. Resolve available files, register streams and schedule prefetch. |
| Kotlin Media3 service | Own audio, actual playback cursor, transport controls, network changes and requests for more playable items. Report transitions, elapsed listening, skips, failures and favorite changes directly to Rust. |
| Svelte player | Present the queue, submit deliberate edits and reconcile on return. Persist account snapshots in IndexedDB. Desktop reports HTML audio events to the same coordinator through Tauri. |
| TypeScript queue feature | Keep pure ordering and edit operations independently usable without Tauri, network access or storage. Preserve occurrence IDs through edits, including duplicate songs. |

Use the session-scoped loopback channel already used by Android favorites. Add a private playback endpoint for events and refill requests, independent of WebView callbacks. Validate the session, occurrence and revision. Return registered local media URLs and metadata only. Invalidate the channel and cancel work on sign-out or account replacement. Keep Tauri commands and `src/shared/api` synchronized for UI operations.

### Keep one active queue

- On start or restore, send Rust the whole ordered queue, current occurrence, source, exclusions, known catalog and preferences. Update these as they change. Media3's 40 upcoming items are a rolling window. Keep explicit entries beyond that window available without querying Svelte. Never generate ahead of remaining playable requests.
- Give each session a revision and each playback event a sequence number. Serialize edits and advances. Apply UI edits against the expected revision, rebase pending edits by occurrence ID after conflicts and discard stale refill results. Keep unavailable entries pending in their original order. Give every generated occurrence a fresh ID.
- Persist an account-scoped native checkpoint of the cursor, position, pending order, generated items, exclusions and recent context. Journal advances since the last UI acknowledgement so long sessions need no unbounded in-memory history. On return, reconcile the live Media3 cursor and Rust revisions before sending any UI queue update. Merge unseen occurrences into IndexedDB exactly once, then acknowledge and compact. Never restart audio to refresh the view.
- Accept existing IndexedDB snapshots without a native checkpoint. Validate resume after an interrupted save. Review any incompatible storage or command changes with the user before implementation.

## 2. Implement continuous refill for every engine

1. On load, advance, skip, edit, failure and connectivity change, Media3 reports its current occurrence and remaining window. Rust supplies more explicit playable entries first. Replenish the native window before it empties, independently of the engine's generation threshold.
2. When the playable tail reaches the engine threshold, Rust starts one refill per session revision. Keep playback moving during requests. Apply only still-relevant results and append behind committed items. Respond to Media3 off the playback thread. Make repeated requests idempotent and schedule bounded retries in the service even when no further transition occurs.
3. Move rolling prefetch decisions for Android into Rust. Honor the existing cellular allowance, bitrate, cache budget and pinned downloads. Keep the queue window separate from the audio prefetch limit. A zero prefetch preference must still allow normal streaming and queue replenishment.
4. On slow discovery, timeout or lost network, use complete local tracks before the buffer runs out. Recheck files at handoff. Preserve pending online entries and resume their order on reconnect. Relax repeat avoidance when the playable pool is exhausted. Repeat a single eligible song only if it is the sole option. Never loop the last item merely because a batch ended.
5. If nothing is playable, retain the cursor and enter a waiting state with bounded retries and a visible retry action. Resume on recovery only if playback was requested. Respect pause, stop, audio focus and sign-out. Remove the current unconditional end-of-window replay once native refill and recovery pass testing.

## 3. Preserve Classic and introduce engine selection

- Characterize today's behavior with fixture tests before extracting it. Classic keeps the initial 25-result instant mix, last playable seed, two-track refill threshold, batches of up to eight, random and local fallbacks, and repeat rules.
- Add a **Track continuation** selector in Settings. Register **Personalized** as the default for new and existing listeners without a saved choice, and **Classic** as the previous behavior. Store a stable engine ID per account. Resolve unknown IDs to the default. Changing the setting cancels outstanding discovery and applies on the next refill. Leave the playing item and existing queue intact.
- Put both engines and the typed registry in `src-tauri/src/continuation/`. Each engine supplies a stable ID, display label, refill policy, candidate requests and deterministic selection from plain context and candidates. Keep engine rules independent of Tauri, Media3, HTTP and storage. The coordinator handles cancellation, caching and adapter calls. Both platforms use the same Rust implementation.
- Generate Settings choices from the registry. Prove a third test engine works without changing Kotlin, Svelte or the coordinator. Keep scrobbling separately switchable. Migrate the current WebView refill paths only after comparing Classic with the existing TypeScript fixtures. Disable competing UI refill and prefetch jobs when native ownership starts.

## 4. Collect musical context and preferences

- For an instant mix, retain the original selection across refills. For an ordinary queue, derive the anchor from the last deliberate selection and recent enjoyed tracks near the end. Use the preceding playable track for transitions. A generated suggestion becomes positive context only after listening. A quick skip never becomes a seed.
- Persist optional account-scoped context alongside the queue. Restore older snapshots without rewriting them. Retain the last three enjoyed tracks and a bounded recent history. Treat manual choices, favorites, replays and substantial listens as positive signals. Discount skips below the account’s threshold (15 seconds by default) and exclude removed songs for this session. Ignore seeks, interruptions, failed playback and automatic recovery loops. Keep local feedback independent of the server scrobbling switch.
- In Rust preserve valid sonic scores alongside entries in a new candidate response. Keep existing Home and Classic results unchanged. Check sonicSimilarity support and fall back to getSimilarSongs2 using the appropriate song or artist ID. Use ordinal rank when scores are missing. Cache results by account and seed, coalesce duplicate requests and limit concurrent lookups to two. Never delay starting playback.
- Use starred tracks, capped play counts and artist affinity. Index membership of the signed-in user's NaviBeat playlists only after exact owner and six-field nb1 validation. Refresh changed playlists in the background. Use membership as a boost only for musically relevant candidates. Missing analysis, sparse history and unavailable playlists must all work independently.

## 5. Rank Personalized continuations

Refill at two playable tracks ahead and aim for five generated tracks ahead. Rank one position at a time. Reuse cached neighbors for each new predecessor and progressively fetch missing matches. Commit a playable first suggestion before waiting for a full batch.

| Initial signal | Weight |
| --- | ---: |
| Similarity to preceding track | 35% |
| Recent enjoyed tracks | 25% |
| Original selection | 15% |
| Personal affinity | 20% |
| Freshness | 5% |

Normalize signals to 0–1 and redistribute missing weights across available signals. Reduce the anchor weight gradually toward 5% over ten enjoyed tracks, assigning the difference to recent context. Keep at least one musical match when available. Discount consecutive artists, more than two appearances in ten tracks and repeated albums. Prefer tracks outside the last 30 plays. Break ties deterministically. Treat weights as initial hypotheses.

When matches run out, widen to recent and original seeds, related artists and genres, then familiar local matches and finally library shuffle. Relax diversity and recency before repeating the current song. Offline, intersect with complete local files. Always exclude failed and removed tracks. Never remove unreachable explicit entries.

After a skip or deliberate insertion, reconsider only untouched generated suggestions beyond the committed next track. Protect reordered items, duplicate requests and the native playback cursor. Reject stale results after account, engine, queue or connectivity changes. Reconcile Media3 advances before replacing a tail.

## 6. Release checks

- **Prove independence.** Disable WebView polling, timers and UI commands after initial handoff. Exercise both engines and every start mode above with short fixture tracks. Run past 40 advances and at least three generated refills per engine. Trace native requests, occurrence IDs and transitions. Fail on waiting for the UI, unexpected repeats, duplicate submissions or skipped explicit entries. Confirm a playlist longer than 40 finishes in order before suggestions begin.
- **Test sustained playback.** Run an overnight locked-screen session on a physical Android device, including activity destruction, headset skips, pause, audio focus loss and recovery. Record refill latency, stalls, memory growth, battery use and network traffic. Verify one active player and uninterrupted audio when reopening.
- **Exercise failures.** Test airplane mode with zero, one and several local tracks, incomplete cache files, a server outage while Android reports connectivity, missing similarity support, reconnection, cellular prefetch disabled and repeated failures. Verify no busy loop, no surprise resume and no fallback to removed tracks.
- **Check reconciliation.** Race delayed responses against edits, undo, duplicate occurrences, engine changes and sign-out. Restore old snapshots, interrupt checkpoint writes and return after several background batches. Compare the native cursor, position, history and upcoming order with the UI and saved queue. Verify local feedback with scrobbling off and correct offline submissions when enabled.
- **Compare results.** Replay identical sessions with both engines. Confirm Classic parity, default selection and persistence. Vary favorites, skips and owned playlists against fixed sonic results. Measure adjacent similarity, artist runs, repeat rate and request count. Include cold starts and missing scores. Check desktop HTML audio, keyboard controls and narrow settings.
- Record evidence in [validation](validation.md). Update product, design and playback records as ownership changes ship. Keep the existing behavior documented until then.
