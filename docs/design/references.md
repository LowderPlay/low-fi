# Listening patterns worth borrowing

These publisher screenshots and walkthroughs document specific releases. The Low-fi choices below are proposals. The linked images stay with their publishers.

## What gets the first tap?

| Visual reference | Observed pattern | Low-fi application |
| --- | --- | --- |
| [Spotify · mobile Home, 2020](https://newsroom.spotify.com/2020-03-09/get-to-your-favorites-faster-with-spotifys-new-home-screen/) | Six familiar choices precede discovery. | Feature recommendations and Favorites. Keep resume in the expandable bottom player. Let artwork identify a collection. Skip the greeting on a small screen. |
| [YouTube Music · My Mixes, 2020](https://blog.youtube/news-and-events/youtube-music-brings-personalization-your-everyday-moods-and-moments/) | A few artist names hint at how each mix sounds. | Show a real seed artist or two playlist artists under a title. Keep a generated playlist's server name. Put integration details in its menu. |
| [Apple Music · Favorites](https://support.apple.com/en-ca/111118) | A mark on the player feeds a playable collection in the library. | Use the same favorite symbol on tracks and the Home shortcut. Give the collection a direct play action. |
| [Apple Music · Playing Next on Android and iPhone](https://support.apple.com/en-ie/109336) | The player opens from the bottom strip. Immediate insertion and appending are separate actions. | Keep play/pause visible while browsing. Offer “Play next” and “Add to queue” in the track menu. Confirm a quick swipe with “Playing next” and Undo. |
| [Spotify · desktop redesign, 2023](https://newsroom.spotify.com/2023-06-20/spotify-desktop-experience-redesign-your-library-now-playing-views-customize/) | A collapsible library sits beside the browsing area. A right pane follows playback. | Keep Search and playlists on the left. Use the extra pane for the upcoming queue. Collapse it before track titles become unreadable. Preserve the current track, focus and scroll position across resizing. |

## Checks for the next design review

- **One hand, 360 dp wide.** Resume and open Search without scrolling. Keep interactive targets at least 48 dp. Test a long artist name at enlarged text size. Let a title wrap before sacrificing the play control.
- **Gesture navigation.** Start a row swipe inside the content. Leave both edges to Android Back and the bottom inset to Home. A diagonal scroll should never add a song. Make the same action available by menu, keyboard and right-click.
- **Airplane mode.** Try a partly downloaded playlist. Show how many tracks can play and allow playing that subset. Retain the queue order when reconnecting.
- **Keyboard and narrow desktop.** Tab to the player, invoke the queue and dismiss it. Space controls playback outside editable fields and focused controls. Verify focus returns to the opener.

Platform guidance for [adaptive layouts, keyboard, touch and pointer input](https://developer.android.com/develop/adaptive-apps/quality-guidelines/adaptive-app-quality/tier-2) and [Android system gesture insets](https://developer.android.com/design/ui/mobile/guides/foundations/system-bars).
