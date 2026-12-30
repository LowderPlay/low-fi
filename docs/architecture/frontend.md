# Frontend layers

Low-fi uses Feature-Sliced Design under `src/`. A slice groups code for one capability. Import lower layers through the slice directory, e.g. `features/queue`. Inside a slice, use relative imports directly. Keep sibling slices independent, including type imports.

| Layer | Low-fi responsibility |
| --- | --- |
| `app` | Mount Svelte and load global styles and fonts. |
| `pages/listening` | Compose the adaptive shell, navigation, sign-in, library views and settings. |
| `widgets/player` | Coordinate playback, persistence, the mini-player, lyrics, controls and queue views. |
| `features` | Implement independent actions in `browse`, `queue`, `scrobbling` and `downloads`. |
| `entities/music` | Define songs, collections, credits, lyrics and library rules. |
| `shared` | Expose Tauri commands through `api` and reusable utilities through `lib/gestures` and `lib/theme`. |

Use `index.ts` as the public API of each slice. Split larger slices into `model/` and `ui/` as needed. App and Shared organize code by purpose without slices.

The player supplies the state and callbacks required by downloads. Downloads never imports the player. Queue edits use music data alone and run in Node without Svelte, IndexedDB or Tauri. The player submits those edits to the [Rust continuation coordinator](continuation.md) and reads revised snapshots. The Android service owns background advancement.

`pnpm lint` checks relative imports in TypeScript and Svelte scripts for upward dependencies, sibling slices and private paths. See [playback and storage](playback.md) for native ownership.

## Settings and player gestures

Vite exposes the version from the Tauri configuration to Settings at build time. The Tauri opener plugin handles the GitHub link outside the player. Its URL permission is limited to the project repository.

The listening page uses the same navigation history for settings categories and library views. Streaming and download menus share the bitrate selector. Streaming changes apply through the player, while permanent downloads use the account’s download plan. The main view and narrow queue share the mini-player. Mobile credits stay inside the title button. The wide desktop bar renders the shared artist and album links alongside it. Desktop volume and seek controls stay on the main bar. On narrow screens the expanded Player handles upward swipes once its content has reached the bottom. Lyrics and queue rows retain their own scrolling and gestures.

## Artist sorting

Date sorting in Artists also requests the full album catalog through the existing library loader. Prefer the artist index’s valid `created` timestamp. Otherwise use the earliest valid `created` across locally known tracks and albums credited to that artist ID. A cached or partial catalog can only approximate the first addition. Equal or unknown dates sort by name.

## Long lists

Library categories, Favorites, Downloads and search results render in batches of 60. An intersection observer rooted at the browsing pane loads the next batch within 300 pixels of the bottom. The same button works manually without observer support. Each category keeps its limit when returning from detail pages. Search resets its limit on query or filter changes. Paging uses the available sorted results and preserves the full selection for queue and download actions. Server search limits and album catalog fetching are independent of rendering.

## Home and artwork

The listening page persists Home, artwork and desktop volume wheel preferences with the other device settings. Each Low-fi mix has a device visibility preference. Disabling Discover Daily or the current-track mix stops that card from requesting or applying previews. NaviBeat visibility is stored by account key and playlist ID, so renaming a playlist preserves its setting. These preferences only filter Made for you. When no cards remain, Home falls back to Recently added if albums are available.

HomeRows uses horizontal scroll snapping and mounts the current page and its neighbors. Track selection uses the absolute index in the full section. Favorites and playlists come from the account snapshot. Entering the last Library shuffle page online requests another random batch. Append unseen IDs only if the original list is still current. A failed request leaves existing pages usable.

Cover tries the supplied artwork, then the artist index cover ID for the credited artist when enabled. Both paths use the existing Rust cover proxy and cache. Avoid retrying identical IDs. Queue rows own the left swipe, excluding the drag handle, and remove by occurrence key.
