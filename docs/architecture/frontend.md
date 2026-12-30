# Frontend layers

Low-fi uses Feature-Sliced Design under `src/`. A slice groups code for one capability. Import lower layers through the slice directory, e.g. `features/queue`. Inside a slice, use relative imports directly. Keep sibling slices independent, including type imports.

| Layer | Low-fi responsibility |
| --- | --- |
| `app` | Mount Svelte and load global styles and fonts. |
| `pages/listening` | Compose the adaptive shell, navigation, sign-in, library views and settings. |
| `widgets/player` | Coordinate playback, persistence, the mini-player, lyrics, controls and queue views. |
| `features` | Implement independent actions in `browse`, `queue` and `downloads`. |
| `entities/music` | Define songs, collections, credits, lyrics and library rules. |
| `shared` | Expose Tauri commands through `api` and reusable utilities through `lib/gestures` and `lib/theme`. |

Use `index.ts` as the public API of each slice. Split larger slices into `model/` and `ui/` as needed. App and Shared organize code by purpose without slices.

The player supplies the state and callbacks required by downloads. Downloads never imports the player. Queue operations use music data alone and run in Node without Svelte, IndexedDB or Tauri.

`pnpm lint` checks relative imports in TypeScript and Svelte scripts for upward dependencies, sibling slices and private paths. See [playback and storage](playback.md) for native ownership.
