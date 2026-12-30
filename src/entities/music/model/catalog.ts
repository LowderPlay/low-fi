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
