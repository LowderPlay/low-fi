# Octo-Fiesta recommendations and track labels

Proposed work for [continuous listening](../architecture/continuation.md) and [discovery](../architecture/discovery.md). Keep Personalized and Classic. No new settings, server changes or provider login. Start with the existing successful Personalized playback as a baseline.

## What listeners should hear

“Library” means a track indexed by the music server. “On device” means a complete playable copy. An external song can be on the device, and a library song can require a connection.

| Situation | Expected result |
| --- | --- |
| The same recording appears in the library and on an external service | Suggest the eligible library copy once, using the best evidence from both results. |
| Two different songs fit the session about equally well | Prefer the library song. |
| A strong external match competes with an unrelated library fallback | Play the external match. Avoid filling a fixed share of the queue from either source. |
| A listener starts an external track or selects Play next | Honor the exact selection, including repeats. Only rank generated suggestions. |
| Only external matches exist | Continue from them. A library match from a different seed can bring the queue back into the library. |
| The device loses connectivity | Choose among complete device copies of either origin. Keep unavailable requests pending. |

## 1. Identify tracks once and show their source

- In the Rust server adapter, use the existing extension check for `octoFiesta` v1. Recognize `isExternal` and parse `ext-{provider}-song-{id}` only for confirmed Octo-Fiesta accounts. Preserve the full opaque ID, including hyphens. When the flag is absent use a valid external ID as a fallback. Honor an explicit false flag. Use a generic external label if the provider is unknown.
- Normalize search, playlist, album, mix and refill entries consistently. Keep origin separate from recommendation source and media availability. Carry optional origin metadata through Rust songs, Tauri responses and the music entity. Preserve existing account keys, queue occurrence keys, saved snapshots and checkpoints. Read old entries without guessing from arbitrary Subsonic IDs. Refresh origin when confirmed metadata arrives.
- Add a small noninteractive source icon to `TrackTitle.svelte` beside the title. Give it an accessible name such as “External track, YouTube Music”. Show the provider in plain text in track actions. Leave library titles unchanged. Cover the separate expanded title in `Playback.svelte` too. Keep the favorite heart, offline status and controls visible when titles truncate.
- For search, prefer library results for equivalent matches and keep distinct versions discoverable. Preserve album, playlist and explicit queue order.

**Done when** a search result keeps the same label through Play next, Android background advance, queue restore and offline playback. A plain Subsonic server with an ID starting in `ext-` has no new labels or behavior.

## 2. Improve the candidates available to Personalized

Today `Server::matches` returns immediately for nonempty sonic matches. Otherwise it calls `getSimilarSongs2`. Octo-Fiesta [mixes library and provider radio](https://github.com/V1ck3s/octo-fiesta/blob/365209571eed75bb3e6b7e365bc857cc4e2f74c2/octo-fiesta/Controllers/SubSonicController.Similar.cs#L181-L224) on the latter endpoint. An external seed can return provider radio alone. Seeing an external track in the queue does not establish which lookup supplied it.

- For Personalized on Octo-Fiesta, retain sonic matches for library seeds. Supplement the current transition seed with `getSimilarSongs2` even when sonic matches exist. For external seeds go straight to radio with the song ID. Reuse cached neighbors for the original selection and recently enjoyed songs. Avoid doubling network calls for every seed.
- Preserve the two-request concurrency limit across sources, the existing three-second lookup budget, revision checks and cancellation on edits. Keep usable partial results when one request fails. Near queue exhaustion use available matches immediately. Cache successful sources independently per account and seed so a timeout cannot erase good results or suppress retries indefinitely.
- Keep the Home current-track mix and Personalized instant mix consistent on source detection, duplicate handling and library preference. The Home preview uses the separate `mix` command and should not advance playback state. Preserve Classic server order and the existing path on servers without Octo-Fiesta.
- Track sonic score and radio position separately in `discovery.rs`. Radio order is relative evidence within a returned list. A first-place radio result is not a measured perfect sonic match. Count a recording only once per seed. Keep provider metadata out of the pure ranking policy.

## 3. Prefer library recordings in the Rust engine

1. Apply availability, failure, removal and explicit queue constraints first. Group generated candidates by confirmed recording identity across the returned pools and known library songs. Prefer a recording MBID or shared ISRC with compatible duration and version. Keep live, studio, remix and ambiguous matches separate. Never merge by title alone or make a search request per candidate.
2. Carry the strongest match evidence to the eligible library representative. Apply recent-play and skip suppression across confirmed copies so a second ID cannot immediately bring a skipped recording back. Keep the original media IDs for playback, downloads and history. This does not migrate favorites or rewrite explicit queue entries.
3. Preserve the existing relevance tiers, session context, AudioMuse scores, NaviBeat affinity and diversity penalties in `engine.rs`. Treat missing provider play counts as unknown. Do not reward every external song as unheard. Use a shared artist identifier when available for artist repetition checks across catalogs.
4. Within the highest eligible relevance tier, compare the best library song with the best overall song after ranking. Prefer the library song if it is within 0.02 of the best score. Start radio relevance at 0.95 and give unknown external play counts half the freshness bonus. Test both sides of the margin with known and missing play counts. Keep deterministic ties and avoid a source quota.
5. Keep ranking in Rust for both Media3 and desktop. Preserve the TypeScript queue feature's independence from transport and storage. Do not expand speculative audio prefetch just because more candidates are available.

## 4. Verify before release

Extend the Subsonic fixture and focused Rust and frontend tests. Use fictional tracks. Record selected IDs and source counts in test results, never credentials or signed URLs.

- Compare the same seed and history before and after the change. Include both sources succeeding, either source timing out, empty radio, all-external seeds, a skipped duplicate, two close scores on either side of the margin, and an unrelated local fallback. Verify no duplicate recordings and no provider request on ordinary servers.
- Exercise Home, instant mix, continuous playback after a NaviBeat playlist, manual edits during lookup, offline recovery, and a restored queue from before the change. Check that the generated tail can move from external back to library tracks.
- Check narrow Android layouts with long titles, a heart and an offline indicator. Check screen reader labels and desktop keyboard access. Advance across two refills with the Android activity closed. Verify the same ordering for identical inputs on desktop.
- Run the repository format, lint, frontend and Rust checks. Record actual runs and outstanding device checks in [validation](validation.md). Update the product brief, interaction guidance and affected architecture docs as behavior ships.

**Separate follow-up.** External favorite reconciliation after a server import, cross-device history and external scrobbling have different persistence requirements. This plan leaves star and scrobble semantics unchanged. An external marker alone does not mean a play was recorded by Navidrome.
