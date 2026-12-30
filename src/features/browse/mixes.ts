import { unique, type List, type Song } from "../../entities/music"

export const homeMixes = {
  daily: {
    name: "Discover Daily",
    notes: "Fresh suggestions each day, starting with your favorites.",
  },
  deepCuts: { name: "Deep Cuts", notes: "Less familiar tracks by artists in your favorites." },
  onRepeat: { name: "On Repeat", notes: "Your most played tracks with at least two plays." },
} as const

function mix(key: keyof typeof homeMixes, songs: Song[]): List {
  const tracks = songs.slice(0, 25)
  return {
    ...homeMixes[key],
    kind: "Mix",
    id: "low-fi:" + key,
    tracks,
    coverArt: tracks.find((song) => song.coverArt)?.coverArt,
  }
}

const artist = (song: Song) => song.artistId || song.artist?.trim().toLowerCase()

export function libraryMixes(
  catalog: Song[],
  favorites: Song[],
  enabled: { deepCuts: boolean; onRepeat: boolean },
) {
  const lists: List[] = []
  if (enabled.deepCuts && favorites.length) {
    const artists = new Set(favorites.map(artist).filter(Boolean))
    const liked = new Set(favorites.map((song) => song.id))
    const tracks = catalog.filter(
      (song) =>
        artists.has(artist(song)) &&
        !liked.has(song.id) &&
        !song.starred &&
        (song.playCount ?? 0) < 2,
    )
    if (tracks.length) lists.push(mix("deepCuts", tracks))
  }
  if (enabled.onRepeat) {
    const tracks = catalog
      .filter((song) => (song.playCount ?? 0) >= 2)
      .sort((a, b) => b.playCount! - a.playCount!)
    if (tracks.length) lists.push(mix("onRepeat", tracks))
  }
  return lists
}

export async function discoverDaily(
  day: string,
  favorites: Song[],
  shuffle: Song[],
  load: (seed: Song) => Promise<Song[]>,
) {
  const pool = favorites.length ? favorites : shuffle
  if (!pool.length) return
  const start = (Date.parse(day) / 86400000) % pool.length
  const first = pool[start]
  const second = [...pool.slice(start + 1), ...pool.slice(0, start)].find(
    (song) => artist(song) !== artist(first),
  )
  const seeds = second ? [first, second] : [first]
  const batches = await Promise.allSettled(seeds.map(load))
  const excluded = new Set([...favorites, ...seeds].map((song) => song.id))
  const results = batches.map((batch) => {
    if (batch.status === "fulfilled") return batch.value
    console.warn("Daily recommendations unavailable for one seed", batch.reason?.kind)
    return []
  })
  const candidates: Song[] = []
  const longest = Math.max(...results.map((batch) => batch.length))
  for (let i = 0; i < longest; i++) {
    for (const batch of results) if (batch[i]) candidates.push(batch[i])
  }
  const counts = new Map<string, number>()
  const tracks = unique(candidates)
    .filter((song) => !excluded.has(song.id) && !song.starred && !song.playCount)
    .sort((a, b) => Number(b.origin?.kind === "external") - Number(a.origin?.kind === "external"))
    .filter((song) => {
      const key = artist(song)
      if (!key) return true
      const count = counts.get(key) ?? 0
      counts.set(key, count + 1)
      return count < 2
    })
  if (tracks.length) return { ...mix("daily", tracks), created: day }
}
