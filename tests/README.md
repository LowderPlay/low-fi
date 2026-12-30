# Local listening fixture

From the repository root, run `python3 tests/fixture.py` with Python 3.10+ and FFmpeg with libmp3lame on PATH. The fixture binds only to 127.0.0.1 on port 4853. Leave the terminal open. Ctrl+C stops it and resets any favorite changes.

| Client                  | Server address                                                        |
| ----------------------- | --------------------------------------------------------------------- |
| Desktop                 | `http://127.0.0.1:4853`                                               |
| Android Studio emulator | Use the ADB reverse mapping below.                                    |
| Android over USB        | Run `adb reverse tcp:4853 tcp:4853`, then use `http://127.0.0.1:4853` |

Enter **demo** for both username and password. Use only these synthetic credentials with the HTTP fixture. To remove an ADB reverse mapping after testing, run `adb reverse --remove tcp:4853`.

## Manual checks

1. Open Lumi from the artist index or Search. Expect a biography, popular tracks and two releases, Slow Motion and High Water. Check that the artist page for North Parade also works without a biography. Open Slow Motion and check the album notes, year and genre. Expect six tracks, starting with Window Seat. Play at low volume. Every track uses the same quiet 20-second test tone generated in memory. The photos come from the [mockup](../docs/design/mockups.html) and retain their [credits](../docs/design/credits.md).
2. Open Lyrics. Original sample text changes every four seconds. All That Remains uses plain text. Start a mix to exercise synthetic sonic matches. Check Roadside alongside playlists with NaviBeat comments.
3. Star a song and refresh. Check the favorite change, then download a song and allow prefetch to finish. Stop the fixture. Verify playback and queue edits with cached and downloaded tracks. Restart the fixture and verify recovery.

The fixture implements the subset of Subsonic used by Low-fi. It uses deterministic recommendations, identical audio and in-memory state. Validate actual server compatibility, codec diversity and timing under poor cellular coverage separately.

## Scrobbling

Play a 20-second fixture track for at least 10 seconds. Expect one `scrobble` line for that song. Skip the next track immediately and confirm it is absent from submissions. Remove the ADB reverse mapping during cached playback, background the app and restore the mapping. Return to the app and check that qualifying offline plays arrive. In Settings → Playback turn off Scrobble plays, restart and play another track. Expect no new submissions.

## Accelerated background playback

Use `python3 tests/fixture.py --fast` for one-second tones and 45 occurrences in Roadside. Use a fresh fixture account cache to avoid previously stored 20-second files. Play Roadside, remove the Android activity from Recents, lock the screen and let the playlist finish. Verify Media3 changes tracks past the initial 40 and continues after the 45th. Reopen, check the cursor and repeat with the other engine. With complete cached files, repeat after disabling both Wi-Fi and mobile data. Test long real tracks separately.

## Home and artwork

Slow Motion omits the track cover ID. All That Remains points to an unavailable image. Expect artist photos for both, then disc icons when the fallback is off. In Settings → Home screen disable all Low-fi mixes, set Playlists to two rows and reopen Home. Expect Daily Mix first and three playlist pages ending with After Dark. Swipe back to the first page. Hide Daily Mix in the NaviBeat settings and verify it remains in Playlists after restart. Enable Discover Daily with Current track mix still off and open the new card. Reach the final Library shuffle page and check for one more random batch. The fixture returns the same IDs, so the list should stay the same length.

## Automatic paging and live playback

Run `python3 tests/fixture.py --large` for 125 extra artists and albums. Scroll through Artists and Albums without pressing Show more. Reach Test Artist 125 and Test Album 125, open a detail and go back.

With Now playing enabled under Settings → Playback, expect a `nowPlaying` line when playback starts. Keep the screen off through a track change. Each new track should be reported once. Disable Now playing, leave Scrobble plays on and play another song. Only the qualifying history entry should appear.

Play Slow Motion with adaptive colors enabled and leave Home visible through the next track. Check the fixture log for repeated requests for the missing cover on All That Remains. Expect one failed attempt per connected session even during recommendation updates. Enable artist fallback and check the portrait. Disconnect the fixture, run a search until the app reports Offline, then reconnect. The missing cover should get a fresh attempt.

## Octo-Fiesta

Run `python3 tests/fixture.py --octo` for mixed radio and sonic results. Search for Window Seat. Expect the library song first, an external copy and a separate live version. Search for Night Drive to check truncation, the YouTube Music label, Play next and downloads. Combine with `--fast` for background advance. Leave out `--octo` for the ordinary server.
