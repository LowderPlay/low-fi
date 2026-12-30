export type Credit = { id: string; name: string }
type AlbumDate = { year?: number; month?: number; day?: number }
export type Item = {
  created?: string
  changed?: string
  releaseDate?: AlbumDate
  originalReleaseDate?: AlbumDate
  artistId?: string
  artists?: Credit[]
  albumCount?: number
  album?: Item[]
  localTracks?: boolean
  biography?: string
  notes?: string
  genre?: string
  genres?: { name: string }[]
  recordLabels?: { name: string }[]
  releaseTypes?: string[]
  playCount?: number
  id: string
  name: string
  artist?: string
  coverArt?: string
  owner?: string
  comment?: string
  year?: number
  songCount?: number
  duration?: number
}
export type Song = {
  origin?: { kind: "library" } | { kind: "external"; provider?: string | null }
  created?: string
  artists?: Credit[]
  genre?: string
  year?: number
  playCount?: number
  id: string
  title: string
  artist?: string
  album?: string
  artistId?: string
  albumId?: string
  coverArt?: string
  duration?: number
  starred?: string
}
export type List = Item & { kind: "Album" | "Playlist" | "Mix" | "Artist"; tracks: Song[] }
export type Home = {
  libraryAlbums?: Item[]
  artists?: Item[]
  albums: Item[]
  recent: Item[]
  playlists: Item[]
  songs: Song[]
  favorites: Song[]
}
export type Lyric = {
  synced: boolean
  offset?: number
  line: { start?: number; end?: number; value: string }[]
}
export type Status = Record<string, "cached" | "downloaded">
export const unique = <T extends { id: string }>(all: T[]) =>
  Array.from(new Map(all.map((x) => [x.id, x])).values())
export const clock = (n = 0) =>
  Math.floor(n / 60) + ":" + String(Math.floor(n % 60)).padStart(2, "0")
export function activeLine(l: Lyric | undefined, seconds: number) {
  if (!l?.synced) return -1
  const t = seconds * 1000 + (l.offset || 0)
  for (let i = l.line.length - 1; i >= 0; i--) {
    const line = l.line[i]
    if (line.start !== undefined && line.start <= t)
      return line.end === undefined || line.end > t ? i : -1
  }
  return -1
}
export function instantMix(seed: Song, recommendations: Song[] = []): List {
  return {
    id: "instant:" + seed.id,
    kind: "Mix",
    name: "Based on " + seed.title,
    coverArt: seed.coverArt,
    tracks: [seed, ...unique(recommendations).filter((s) => s.id && s.title && s.id !== seed.id)],
  }
}

export function searchSongs(results: Song[]) {
  const songs = unique(results)
  const groups = new Map<string, number[]>()
  songs.forEach((song, index) => {
    if (!song.origin || !song.artist) return
    const key = JSON.stringify([song.title.trim().toLowerCase(), song.artist.trim().toLowerCase()])
    const positions = groups.get(key) ?? []
    positions.push(index)
    groups.set(key, positions)
  })
  for (const positions of groups.values()) {
    if (positions.length < 2) continue
    const matches = positions
      .map((i) => songs[i])
      .sort((a, b) => Number(a.origin?.kind === "external") - Number(b.origin?.kind === "external"))
    positions.forEach((index, i) => (songs[index] = matches[i]))
  }
  return songs
}

export function sourceLabel(origin: Song["origin"]) {
  if (origin?.kind === "external")
    return origin.provider ? "External track, " + origin.provider : "External track"
}
