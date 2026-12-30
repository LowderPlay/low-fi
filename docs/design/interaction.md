# After hours

The selected direction uses a charcoal background, compact type, large covers and a persistent bottom player. Discovery and favorites lead Home. Search replaces the history shortcut at the top. The bottom destinations are Home, Favorites and Library. Search opens with focus in the field and retains local results if coverage drops.

Show a small filled heart after a favorited song’s title in library rows, search, downloads, the queue, the mobile mini-player and track options. The desktop bar, expanded player and Android media notification offer a toggle. Start instant mix plays the selected song immediately, then adds similar songs to the queue.

## Browsing the library

On Home, tap the play button on a Made for you mix, playlist or album cover to start playback without leaving Home. Tap elsewhere on the cover to open its track list.

Settings → Home screen controls the Current track mix card and the rows per page for Favorites, Playlists and Library shuffle. Keep the card enabled initially. Start with two favorites on small screens or four on desktop, four playlists and eight shuffle tracks. Swipe horizontally or use the arrow buttons to page through each list. Keep Play next in the track menu on Home.

- **Album** shows the cover, artist, year, track count and total minutes. Number tracks in album order and omit repeated covers and artist names for a single-artist record.
- **Playlist** keeps each track’s artwork and artist. Preserve server titles and show NaviBeat attribution for identified generated mixes. Both detail pages offer Play and Shuffle and show a playable count offline.
- **Search** opens with recent queries and recently added music. Match song, artist, album and playlist names locally. Group results by type and let listeners narrow them with All, Songs, Albums or Playlists. Selecting a song starts that track alone and lets autoplay continue from it. Back from a result restores the query and filter.

## Playback in one place

Show focus outlines for keyboard navigation and hide them during pointer use.

On mobile, tap the mini-player artwork, title or plain-text credits, or swipe up to expand. In the desktop bar, use larger text and link each artist and the album separately. The artwork and title return to the player. When the current title overflows in the player or bottom bar, scroll it slowly back and forth with a pause at each end. Keep shorter titles still and use an ellipsis with reduced motion. Scroll down from the player or use Queue to see the current track. Scroll up within the queue to read earlier tracks. Keep Back to player visible throughout the queue. On mobile, keep the same mini-player below the queue as on Home. Preserve seek gestures and independent lyric scrolling. Play resumes the saved occurrence and position. Horizontal swipes skip tracks. Offer visible transport controls too. Back or a downward swipe on the cover or player header collapses to the same browsing position. Hold a song to open its options. Drag down from the top of the options sheet or tap outside to dismiss. Keep 16 pixels between the 62-pixel cover and track details. Swipes follow the finger and settle on release. Reduced motion skips entrance and settling animations.

- **Player** shows the cover, track, favorite action, seek bar and transport. Keep the queue and lyrics within thumb reach. Desktop uses a right pane with transport anchored below. Let the cover nearly fill the height of the desktop bar. Scrolling the wheel over the volume slider changes volume by five percentage points per step by default. Change the step in Settings → Playback → Volume.
- **Queue** dims played rows above the highlighted current occurrence. Upcoming rows use full contrast. Align durations in a fixed column with tabular digits across previous, current and upcoming rows. Truncate long titles before hiding time or availability. Keep group names available to screen readers only. Keep unavailable songs in order and allow moving or removing them. Tap a row to move the cursor without reordering. Swipe left on a previous or upcoming row to remove that occurrence. Undo remains available for six seconds after removal. Keep the playing row in place. Drag the handle to reorder upcoming tracks, including unavailable ones. With keyboard focus on the handle, use Up or Down. Outside Home, a right swipe on a browsing row reveals the Play next icon and queues the track on release. Offer the same action and Add to queue in its menu.
- **Lyrics** toggles between lyrics and cover art while retaining transport. Use larger bold white text and a vertical accent bar on the current line, allow tap to seek, and follow the playback clock after scrubbing. Manual scrolling suspends following until the listener taps Follow lyrics. Plain lyrics scroll without seeking. Keep locally saved lyrics readable offline. Show a short unavailable state for missing text.

When coverage drops, keep the current screen, position and selections. Place a small icon after the track details. A circled down arrow marks a download, and a disconnected Wi-Fi icon marks an unavailable stream. Leave online streams unmarked. Keep the artist line clear and provide accessible icon names. Disable only playback for unavailable rows. See [offline behavior](../plan/offline.md).

Desktop keeps seek, volume and mute controls in the bottom player, with a second row in narrow windows. Artist credits open the artist’s profile. Show the first four lines of artist bios and album notes and offer Show more and Show less only when needed. Library, artist and album search grids show large covers with direct play controls. Order albums by descending release date, with undated albums last. Keep recency shelves in server order. Album pages show available release details and notes.

## Settings

Group options in Home screen, Appearance, Playback, Streaming, Downloads and Account. Give each category a brief summary. Place explanations with the controls they describe. Account shows the connected server and username, library refresh or sign-in, and sign-out.

## Appearance

Settings → Appearance lets listeners use artist photos for missing or unreadable covers. Start with this enabled and show a disc when neither image is available. Keep theme controls under Settings → Appearance. Default to Match cover art. Sample the current cover once per artwork revision and tint accents, the player surface and active lyric. Keep text and status legible independently of hue. Check 4.5:1 for normal text and 3:1 for controls. Adjust luminance when needed. Use the last manual accent or apricot for missing art. Ignore stale artwork callbacks and respect reduced motion.

Turning matching off restores the listener's chosen color. Selecting a preset or custom color also switches to manual. Keep this preference across restarts. Keep streaming quality, mobile preloading and the temporary cache limit under Streaming. Keep automatic downloads and their quality under Downloads.

## Review scope

The HTML study uses curated cover colors, a simulated clock, original sample lines and a local queue. Touch and mouse dragging, keyboard reordering and Settings navigation were checked in Chromium at 320, 390, 728 and 1180 CSS pixels. Physical device testing, actual audio, metadata fetching, palette extraction and persistence remain implementation work. The sample lyric excerpt runs from 1:16 to 1:44. The next song demonstrates plain text.

## Library browsing

Library opens with counts and shortcuts to Playlists, Albums, Artists and Downloads. The Albums, Artists and Playlists preview headings open their full categories. Preview sizes stay fixed when category preferences change.

Each category and Favorites remembers its own sort and list, two-column or three-column layout on this device. Albums start in a two-column grid by newest release. Artists and playlists start alphabetically in lists. Artists also offers Recently added and First added. Use the date the artist entered the library, falling back to the earliest known addition of their music. Keep undated artists last in both directions. Play and selecting a song respect the visible order in Downloads and Favorites. Album and playlist detail pages preserve the server’s track sequence.

Library and Albums request album metadata in batches of 500. A completed catalog is saved with the account for offline use. Interrupted requests leave the last snapshot intact. Reveal more entries automatically near the end of long lists and grids. Keep Show more as a keyboard and manual fallback.

## Continuous listening

In Settings → Playback, show Skip threshold below Mix engine when Personalized is selected. Offer presets from 1 to 120 seconds and default to 15 seconds. Explain that after this much listening, a skipped track can still influence recommendations. Keep this choice separate from server sharing.

Now playing shares the current track. Scrobble plays records listening history. Listeners can change either sharing option independently. Personalized is the default. Classic preserves the familiar similar-song order. Changing the choice leaves the current track and already queued music in place. Start instant mix plays the selection immediately. Keep user additions before suggestions and preserve manual reordering. When no music can play, offer Retry. Reopening an active session should show the song already playing without interrupting it.

## Track sources

Place a small globe after an external title. Give it the accessible name “External track” followed by the provider when known. Show the provider in plain text in track actions, falling back to “External track”. Keep the globe out of the tab order. Truncate the title before the globe, favorite heart or availability control. Leave library titles unmarked. A download indicator always describes the copy on this device.
