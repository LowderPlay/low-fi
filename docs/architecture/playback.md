# Playback and storage

Low-fi uses one active server and username. The Tauri session validates login with a Subsonic ping and exposes a fixed set of library requests. A saved login uses Android Keystore-backed encryption or the desktop credential store. The password stays out of browser storage. Disabling Remember me still allows opening saved music and metadata locally. Sign out removes the active profile and its saved login. Local music and metadata stay on this device for the next sign-in to that account.

The Svelte controller persists catalog snapshots, opened collections, lyrics, ordered queue occurrences and elapsed time in IndexedDB. IDs for queue occurrences distinguish multiple copies of a song. Previous, current and upcoming rows are separate. Offline advance skips unplayable entries while retaining their position among upcoming songs. Reconnection updates availability without fetching a replacement queue.

Rust owns network requests and media storage. It binds a loopback listener on an ephemeral port with a random session path. Artwork and track URLs contain no upstream credentials. The proxy shares in-flight transfers between readers, streams incrementally and supports byte ranges. Only completed transfers move from temporary paths into cache or downloads. Both request MP3 streams. The server may choose an alternate supported response. A pin keeps the file outside the temporary budget. Removing a pin removes its local file across playlists.

The temporary budget starts at 512 MB and includes completed audio and artwork. While playing, prefetch selects two missing upcoming tracks, skipping existing local copies. Settings allows zero, one or two on metered Android connections. This setting governs Low-fi prefetch. Normal player buffering can still consume mobile data. Cache cleanup prefers older files and protects upcoming items where possible.

On Android a Media3 service owns audio focus, media controls, playback and automatic advance. The UI supplies up to 40 upcoming occurrences at a time and reconciles with the service while active. WebView suspension can delay queue replenishment, prefetch changes and saving the latest position. Desktop uses an HTML audio element, system media controls where available and the same Rust proxy.

The Home view combines server playlists, similarity results, favorites, recently added or played albums and a library shuffle. Search merges server results with known local metadata. It does not mirror a whole library. A complete audio file is necessary for offline playback. Having a cached track list or recommendation alone does not provide audio.

When at most two playable songs remain ahead, use the last playable song as the recommendation seed. Append up to eight choices, preferring tracks outside the last 30 plays. Fall back to random server tracks and the known library. Offline, use only completed local files. A single playable track can repeat. Explicit additions go ahead of the generated tail. If Android suspends the WebView long enough for Media3 to exhaust its batch, the service can replay the last track until the WebView resumes.

Downloads shows only explicitly pinned tracks. Playback cache is managed internally. Temporary copies are playable offline and are never listed as downloads.
