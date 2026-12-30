<p align="center">
  <img src="src-tauri/icons/icon.png" width="84" alt="">
</p>
<h1 align="center">Low-fi</h1>
<p align="center">
  Play your Navidrome or Subsonic library on Android, Windows, and Linux.
</p>
<p align="center">
  <strong><a href="https://github.com/LowderPlay/low-fi/releases">Download from GitHub Releases</a></strong>
  · <a href="#get-started">Get started</a>
  · <a href="docs/README.md">Documentation</a>
  · <a href="#support-low-fi">Donate</a>
</p>

<p align="center">
  <img src="docs/design/screenshots/home.webp" width="32%" alt="Android Home with personal mixes, favorites, and playlists">
  <img src="docs/design/screenshots/player.webp" width="32%" alt="Android player showing Midnight City by M83 with colors drawn from the album cover">
  <img src="docs/design/screenshots/queue.webp" width="32%" alt="Android queue with upcoming tracks, download indicators, and drag handles">
</p>

## Listen your way

- **Rediscover your library.** Start a mix from a song, revisit favorites with On Repeat, or find less familiar tracks by artists you love in Deep Cuts.
- **Keep listening offline.** Download albums for later. Low-fi also preloads upcoming tracks and keeps anything it can’t play in the queue for when you reconnect.
- **Make the queue yours.** Choose Play next from a song’s menu, drag tracks into order, and pick up where you left off.
- **Follow along.** Read synced lyrics in the player and let the album artwork set the accent color.

![Low-fi on desktop with a three-column album library and the player open to Tame Impala’s Currents](docs/design/screenshots/albums.webp)

## Get started

Choose a package from [GitHub Releases](https://github.com/LowderPlay/low-fi/releases) when available. Look for an **ARM64 APK** on Android, an **EXE** on Windows, or an **AppImage, DEB, or RPM** on Linux. Open Low-fi and sign in with your server’s root URL, username, and password. Prefer HTTPS.

To run the desktop app from source, install the [build prerequisites](docs/plan/build.md), then run `pnpm install --frozen-lockfile && pnpm tauri dev`. You can also try the [local demo library](tests/README.md) without a personal server.

## Support Low-fi

<a href="https://nowpayments.io/donation?api_key=161aad87-4578-45c8-a7d8-331836d559ea" target="_blank" rel="noreferrer noopener">
   <img src="https://nowpayments.io/images/embeds/donation-button-white.svg" alt="Cryptocurrency & Bitcoin donation button by NOWPayments">
</a>
