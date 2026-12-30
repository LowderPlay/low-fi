# Finding a track and staying with it

The listener wants discovery and favorites on Home. Resume belongs to the player. These are review concepts, with no chosen visual system yet.

## Two layouts to compare

**After hours** leads with artwork and artist cues. Charcoal keeps bright covers distinct. Apricot marks selected items and transport actions. Prefer this layout for discovery. Its risk is that sparse libraries may make a personalized heading feel unearned.

**Daylight** starts with favorite tracks. The warm paper background, red ink and serif headings take their cues from printed record catalogs. Familiar songs are easier to scan. Mixes move lower on short screens.

Both designs leave the queue in reach without repeating the current track at the top. Compare time to start a new mix, play a familiar song and resume a paused one. Choose a hierarchy separately from the color preference.

## Interaction proposal

| Surface | Primary action | Alternative or recovery |
| --- | --- | --- |
| Home | Tap a mix to inspect its tracks. Tap a favorite track or playlist play button to start. | Keep an Undo snapshot if replacing an active queue. Open Favorites for Play all and Shuffle. |
| Bottom player | Play resumes the saved occurrence and position. Tap the title or swipe up to expand. | Swipe horizontally to skip. Use visible transport controls for the same actions. Back collapses to the same scroll position. |
| Expanded player | Tap Up next for the full queue. Reorder with the handle. | Offer Move up and Move down in the row menu. Keep the playing occurrence stable. |
| Track row | Swipe right to play next. Confirm with Undo. | Overflow also offers Add to queue, Download, Favorite and available radio actions. Reserve screen edges for Android. |
| Search | Focus the field on entry and show recent searches. Merge local and server matches. | Back dismisses the keyboard first. Retain the query on return. |
| Wide window | Keep navigation left, browsing central and queue right. Player spans the bottom. | Collapse queue then navigation as space runs out. Keep keyboard focus on the same item. |

On first launch, hide the player until a queue exists. With no history, use Recently added and show library search. Hide empty groups. If the connection drops, preserve a playing track and the current scroll position. Show local availability in place. The Offline mock represents a subsequent cold start.

## Preferences

Start with system appearance, streaming quality and Data & storage. Put Home ordering and hidden sections behind the sliders icon. Keep server-specific options in account settings. Hide actions without a usable capability. Preserve explicit downloads when reducing cache size.

## Review evidence

Checked mock layouts in headless Chromium at 320, 360, 390, 728 and 1180 CSS pixels across selected states. At compact widths two favorites leave space for the first playlist. The paired screens depict separate app states. The mock simulates selected navigation and controls only. Validate gesture conflicts, large text, focus, real media and background recovery on hardware.
