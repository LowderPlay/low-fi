import { unique, type Item, type Song, type Status, type List, type Credit } from "./catalog"

export function downloads(tracks: Song[], state: Status) {
  return unique(tracks).filter((track) => state[track.id] === "downloaded")
}

export function availability(status: Status[string] | undefined, online: boolean) {
  if (status === "downloaded") return "downloaded"
  if (online) return "online"
  return status ? "available offline" : "needs connection"
}

type Credited = Pick<Song, "artist" | "artistId" | "artists">
export function credits(item: Credited): Credit[] {
  if (item.artists?.length) return item.artists
  return item.artist ? [{ name: item.artist, id: item.artistId || "" }] : []
}

export function artistCatalog(tracks: Song[], albums: Item[], index: Item[]) {
  const artists = new Map<string, Item>()
  for (const item of [...tracks, ...albums]) {
    const date = Date.parse(item.created || "")
    for (const credit of credits(item)) {
      if (!credit.id) continue
      const artist = artists.get(credit.id) ?? { ...credit, coverArt: item.coverArt }
      if (Number.isFinite(date) && (!artist.created || date < Date.parse(artist.created)))
        artist.created = item.created
      artists.set(credit.id, artist)
    }
  }
  for (const artist of index) {
    const first = artists.get(artist.id)?.created
    artists.set(
      artist.id,
      first && !Number.isFinite(Date.parse(artist.created || ""))
        ? { ...artist, created: first }
        : artist,
    )
  }
  return [...artists.values()]
}

export function localArtist(item: Item, tracks: Song[], albums: Item[]): List {
  const match = (s: Credited) =>
    credits(s).some((c) => (c.id ? c.id === item.id : c.name === item.name))
  const known = tracks.filter(match)
  const album = unique([
    ...known.flatMap((s) =>
      s.albumId && s.album
        ? [
            {
              id: s.albumId,
              name: s.album,
              year: s.year,
              artist: s.artist,
              artistId: s.artistId,
              coverArt: s.coverArt,
            },
          ]
        : [],
    ),
    ...albums.filter(match),
  ])
  return {
    ...item,
    kind: "Artist",
    localTracks: true,
    album,
    tracks: known.sort((a, b) => (b.playCount || 0) - (a.playCount || 0)),
  }
}

export function albumInfo(album: List) {
  const genre =
    album.genres?.map((g) => g.name).join(", ") ||
    album.genre ||
    album.tracks.find((t) => t.genre)?.genre
  const labels = album.recordLabels?.map((l) => l.name).join(", ")
  const type = album.releaseTypes?.join(", ")
  return [type, genre, labels, album.playCount ? album.playCount + " plays" : undefined]
    .filter(Boolean)
    .join(" · ")
}

export function generated(item: Item) {
  return /^nb1:/m.test(item.comment || "")
}

export function personalMixes(playlists: Item[], username: string) {
  const user = username.trim()
  return playlists.filter((item) => user && item.owner === user && generated(item))
}

function release(album: Item) {
  if (album.releaseDate?.year) return album.releaseDate
  if (album.year) return { year: album.year }
  return album.originalReleaseDate
}

export function albumYear(album: Item) {
  return release(album)?.year || undefined
}

export function dateKey(album: Item) {
  const date = release(album)
  if (!date?.year) return 0
  return date.year * 10000 + (date.month || 0) * 100 + (date.day || 0)
}

export function newestFirst(albums: Item[]) {
  return [...albums].sort((a, b) => dateKey(b) - dateKey(a))
}
