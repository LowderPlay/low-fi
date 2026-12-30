# Discovery on a personal server

Made for you includes NaviBeat playlists only when the server supplies an owner matching the signed-in username exactly. Apply this check to live and cached results. Admin visibility, public access and a matching title do not establish ownership. Shared playlists remain browsable in Library and Search. The recommendation based on the listener’s track is independent of playlist ownership.

## Low-fi mixes

The browse feature builds up to 25 tracks per mix. Discover Daily rotates through favorites by local calendar day, falling back to Library shuffle. It requests previews for up to two different artists, interleaves successful results, deduplicates song IDs and prefers external tracks. It skips seeds, favorites and songs with reported plays, then limits each known artist to two songs. Missing play counts can include familiar music. The current-track card shares concurrent preview requests for the same account, engine and song.

The last successful daily selection stays in the account snapshot under `Home:daily` until replaced, including offline or after a failed refresh. No audio download is requested to populate a card. Deep Cuts and On Repeat use the account’s known tracks. Deep Cuts selects nonfavorites by favorite artists with fewer than two reported plays. On Repeat orders songs with at least two plays by descending play count. Empty cards disappear.

## Server discovery

See [track continuation](continuation.md) for the implemented playback engines. The discovery proposals below are based on published documentation checked 30 December 2026. Compatibility with deployed servers still needs testing.

Home should work before the first recommendation arrives. Restore this account’s local queue, favorites and pinned playlists immediately. Refresh each section independently. Give one short reason for a suggestion, such as “Because you played Portishead”. When there is no history, show recently added albums and a library shuffle.

## What the server can supply

| Listening intent | Server evidence | Low-fi behavior when data is missing |
| --- | --- | --- |
| Play favorites | [Navidrome](https://navidrome.org/docs/developers/subsonic-api/) returns songs, artists and albums from `getStarred2`. Starred playlists are excluded. | Use the song subset. Keep playlist pins locally. For an empty list, offer a way to find tracks. |
| Find something familiar | [Album lists](https://opensubsonic.github.io/docs/endpoints/getalbumlist2/) support `recent` and `frequent`. | Use `newest` for newly added albums. Label `getRandomSongs` results as shuffle. Keep these separate from personalized mixes. |
| Start artist radio | [OpenSubsonic](https://opensubsonic.github.io/docs/endpoints/getsimilarsongs2/) specifies an artist ID for `getSimilarSongs2`. `getArtistInfo2` can expose related artists. | Skip artists absent from the library. If radio is empty, offer the artist’s own music. |
| Hear similar tracks | [Navidrome](https://navidrome.org/docs/developers/subsonic-api/) also accepts a song ID for `getSimilarSongs2` and may fill short results with other library tracks. | Prefer explicit sonic matches when available. Else use Navidrome's song seed or offer artist radio on generic servers. |
| Play a mix or playlist | [Navidrome playlists](https://navidrome.org/docs/developers/subsonic-api/) use `getPlaylists` for discovery and `getPlaylist` for ordered entries. Smart playlists can change on read. | Refresh on open. Keep the playing queue as a snapshot, including intentional duplicates. Show saved tracks from the previous snapshot offline. |
| Search immediately | [Navidrome search](https://navidrome.org/docs/developers/subsonic-api/) supports `search3` across artists, albums and songs. A single letter or digit returns no results on Navidrome. | Show local matches immediately, even for one letter. Merge network results by entity type and ID. Show offline availability separately. |

## Optional integrations

**AudioMuse-AI.** A [configured Navidrome plugin](https://navidrome.org/docs/usage/integration/audiomuse/) can supply ordinary similar-song and artist responses. The server administrator handles analysis and credentials. Low-fi can use those results without asking for another login. Similarity describes the seed’s sound. It does not imply a listener will like a track.

Check `getOpenSubsonicExtensions` for [sonicSimilarity v1](https://opensubsonic.github.io/docs/extensions/sonicsimilarity/). If available, use `getSonicSimilarTracks` for a track’s **Instant mix**. A later **Blend into…** action could use `findSonicPath` to connect two songs. The extension identifies a capability, so avoid claiming a specific provider. Hide the blend action on unsupported servers. An incomplete analysis can yield zero matches. Preserve the current queue until a valid replacement is ready.

**NaviBeat.** Its [client contract](https://github.com/nenadjokic/navibeat-mixes#how-clients-can-recognise-these-playlists) embeds a machine-readable line in the playlist comment. Validate all six fields, for example `nb1:timeofday:morning:2026-07-28:affinity:30` (version, kind, slot, date, mode, count). Use valid metadata to group mixes and hide the machine line. Preserve user-configured names. Treat an unknown version, truncated marker or lookalike title as an ordinary playlist. Sparse history can mean no mixes. Collapse an empty section.

## Checks for the first connected prototype

- Compare a generic artist-only server, Navidrome without plugins, and Navidrome with analyzed and unanalyzed tracks. Verify that optional failures never block playback.
- Try a renamed NaviBeat playlist, a hand-made “Daily Mix”, and an interrupted refresh. Verify grouping and queue order after reconnect.
- Disconnect during a mix. Keep unavailable entries visible in the queue, count playable copies, and offer playback of available tracks. Never imply that a cached recommendation includes the audio.

## Lyrics in the player

Use [Navidrome's advertised extensions](https://navidrome.org/docs/developers/subsonic-api/) to detect songLyrics. Request [getLyricsBySongId](https://opensubsonic.github.io/docs/endpoints/getlyricsbysongid/) for the exact song. Prefer synced lines in the selected language. Treat word timing as optional. Without the extension, try getLyrics by artist and title when supported. Ambiguous results should never be attached permanently to the wrong recording.

For [structured lyrics](https://opensubsonic.github.io/docs/responses/structuredlyrics/), compare playback milliseconds plus the signed offset with line starts. Respect explicit ends and gaps. After seeks and track changes recompute from the media position. Never advance on a wall clock during buffering. Render unsynced text without fabricated timing.

Cache by account, song, language and revision. Save available lyrics alongside downloads and prefetch after audio when bandwidth permits. Missing lyrics and failed requests never delay playback.

## External songs

The server adapter checks for `octoFiesta` version 1 before interpreting `isExternal` or the fallback `ext-{provider}-song-{id}` form. An explicit false wins. The full ID stays opaque. Search, collections, Home and playback share optional song origin metadata. Missing metadata in old account snapshots and checkpoints remains unknown until refreshed by ID. Search prefers library entries within equivalent title and artist matches while retaining every distinct ID. See [continuation](continuation.md) for recording identity and mix ranking.
