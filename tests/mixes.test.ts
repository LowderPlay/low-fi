import { test } from "node:test"
import assert from "node:assert/strict"
import { discoverDaily, libraryMixes } from "../src/features/browse"
import type { Song } from "../src/entities/music"

function song(id: string, artist = id, playCount?: number): Song {
  return { id, title: id, artist, playCount }
}

test("Deep Cuts and On Repeat use different listening histories and independent switches", () => {
  const favorite = song("favorite", "North")
  const catalog = [
    favorite,
    song("cut", "North", 1),
    song("other"),
    song("two", "North", 2),
    song("often", "South", 10),
  ]
  const both = { deepCuts: true, onRepeat: true }
  const [cuts, repeat] = libraryMixes(catalog, [favorite], both)
  assert.deepEqual(
    cuts.tracks.map((t) => t.id),
    ["cut"],
  )
  assert.deepEqual(
    repeat.tracks.map((t) => t.id),
    ["often", "two"],
  )
  assert.deepEqual(libraryMixes(catalog, [favorite], { ...both, onRepeat: false }), [cuts])
  assert.deepEqual(libraryMixes(catalog, [favorite], { ...both, deepCuts: false }), [repeat])
  assert.deepEqual(libraryMixes([favorite], [], both), [])
})

test("Discover Daily blends artists, prioritizes external music and limits repeats", async () => {
  const favorites = [song("a"), song("b")]
  const external: Song = { ...song("radio"), origin: { kind: "external" } }
  const daily = await discoverDaily("2026-01-01", favorites, [], async (seed) =>
    seed.id === "a"
      ? [
          song("first"),
          external,
          song("heard", "A", 1),
          song("1", "B"),
          song("2", "B"),
          song("3", "B"),
        ]
      : [song("second"), external, ...favorites],
  )
  assert.deepEqual(
    daily?.tracks.map((t) => t.id),
    ["radio", "first", "second", "1", "2"],
  )
  assert.equal(daily?.created, "2026-01-01")
})

test("Daily rotates shuffle seeds without favorites and keeps partial results", async () => {
  const pool = [song("a"), song("b"), song("c")]
  const load = async (seed: Song) => {
    if (seed.id === "b") throw { kind: "request" }
    return [seed, ...Array.from({ length: 30 }, (_, i) => song(seed.id + i))]
  }
  const first = await discoverDaily("2026-01-01", [], pool, load)
  const next = await discoverDaily("2026-01-02", [], pool, load)
  assert.equal(first?.tracks.length, 25)
  assert.notEqual(first?.tracks[0].id, next?.tracks[0].id)
  assert.equal(await discoverDaily("2026-01-02", [], [pool[1]], load), undefined)
  assert.equal(await discoverDaily("2026-01-02", [], [], load), undefined)
})
