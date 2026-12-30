# Listening without a connection

Design proposal for Low-fi. The defaults below need device and server tests before implementation decisions.

## What the listener sees

Open Home immediately from local data. Keep the queue, search, favorites and playlists in place when Navidrome is unreachable. Show a small **Offline** label and offer **On this device** in the library. Search local titles, artists and albums without waiting for a network timeout. Hide empty recommendation shelves. With no playable music, show **Nothing saved yet** and **Retry connection**.

| Intent | Behavior | What survives |
| --- | --- | --- |
| Download a track, album or playlist | Show progress such as “8 of 12 downloaded”. Offer cancel, retry failed items and remove. Count a track only after checking the complete file is playable. | Keep downloads and metadata in persistent app storage. Removing one collection keeps tracks still saved elsewhere. |
| Replay recently heard music | Reuse complete cached tracks. Show them under On this device, with a “Cached” label distinct from the download checkmark. | Evict least recently used temporary copies first. Clearing the cache preserves downloads and the queue. |
| Keep the queue moving | While playing, prefetch the next two tracks on unmetered connections. Give current playback priority. Recalculate after skip, shuffle or reorder. | Prefetch shares the cache budget. Cancel obsolete work unless also requested as a download. Partial files never count as available offline. |

Group preferences under **Data & storage**. Start with a storage breakdown, cache limit and a switch to allow background transfers on metered networks. Keep explicit streaming separate from automatic transfers. Low disk space pauses new downloads with a **Manage storage** action.

## Resume without losing your place

- Restore queue order, repeats of the same track, shuffle order, current occurrence and elapsed time per server and account. Launch paused. Resume starts at the saved position.
- If the current track is unavailable, preserve its position and offer **Play next available**. During automatic advance skip unavailable entries without deleting them. Stop after one pass if nothing is playable, even with repeat enabled.
- On reconnect, refresh availability without replacing the active queue. If supported, [getPlayQueue](https://opensubsonic.github.io/docs/endpoints/getplayqueue/) can offer a separate **Resume from another device** action. Never require a server round trip to resume a local copy.
- Scope all media and metadata to one server and account. Distinguish the original file from each transcode. Keep credentials and temporary stream URLs out of durable queue entries and logs.

## Risks to validate first

1. **Android background audio.** Test a [Tauri mobile plugin](https://v2.tauri.app/develop/plugins/develop-mobile/) connecting to a [Media3 playback service](https://developer.android.com/media/media3/session/background-playback). Lock the screen, leave the activity, use headset controls, interrupt with a call and reopen. Expect one player, matching progress and no unexpected restart. Separately test process death and paused recovery.
2. **Offline cold start.** Save a playlist, interrupt a transfer, switch to airplane mode and restart. Search, seek and advance through complete tracks. Simulate cache eviction and low storage. Android can reclaim [cache files](https://developer.android.com/training/data-storage/app-specific) and removes app-specific files on uninstall. Evaluate [Media3 downloads](https://developer.android.com/media/media3/exoplayer/downloading-media) under background restrictions and metered network changes.
3. **Server variation.** Compare Navidrome and a second Subsonic server. [Download](https://opensubsonic.github.io/docs/endpoints/download/) returns original media while [stream](https://opensubsonic.github.io/docs/endpoints/stream/) can transcode. Test disabled downloads, XML errors in place of audio, interrupted transfers without range support and unsupported original codecs. Show a specific failure and keep streaming available where permitted.
4. **Desktop parity.** [Tauri uses different system webviews](https://v2.tauri.app/reference/webview-versions/). Before choosing a desktop player, verify MP3, FLAC, AAC and Opus playback, seeking, media keys, suspend and resume on Windows, macOS and Linux. Repeat the offline cold start and queue tests on each target.
