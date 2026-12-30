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
