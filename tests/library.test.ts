import { test } from "node:test"
import assert from "node:assert/strict"
import {
  downloads,
  availability,
  artistCatalog,
  localArtist,
  albumInfo,
  newestFirst,
  credits,
  personalMixes,
} from "../src/entities/music"
const track = {
  id: "one",
  title: "Small Hours",
  artist: "Nu",
  artistId: "r1",
  albumId: "a1",
  album: "Early",
  genre: "Ambient",
}
test("Downloads only shows explicit downloads once", () => {
  const tracks = [track, track, { ...track, id: "two" }]
  assert.deepEqual(downloads(tracks, { one: "cached" }), [])
  assert.deepEqual(downloads(tracks, { one: "downloaded", two: "cached" }), [track])
})
test("temporary copies look like other streams online and remain playable offline", () => {
  assert.equal(availability("cached", true), availability(undefined, true))
  assert.equal(availability("cached", false), "available offline")
  assert.equal(availability(undefined, false), "needs connection")
  assert.equal(availability("downloaded", true), "downloaded")
})
test("artist navigation distinguishes same-name artists and merges multiple credits", () => {
  const other = { ...track, id: "two", artistId: "r2", albumId: "a2" }
  const shared = {
    ...other,
    id: "three",
    artists: [
      { id: "r1", name: "Nu" },
      { id: "r2", name: "Nu" },
    ],
  }
  assert.equal(credits(shared).length, 2)
  const tracks = [track, other, shared]
  const list = artistCatalog(tracks, [], [])
  assert.equal(list.length, 2)
  const local = localArtist(list[0], tracks, [])
  assert.deepEqual(local.tracks, [track, shared])
  assert.equal(local.album?.length, 2)
  assert.equal(local.localTracks, true)
})
test("album details use server fields and fall back to track genre", () => {
  assert.equal(
    albumInfo({ kind: "Album", id: "a", name: "A", tracks: [track], playCount: 5 }),
    "Ambient · 5 plays",
  )
  assert.equal(
    albumInfo({
      kind: "Album",
      id: "a",
      name: "A",
      tracks: [track],
      genres: [{ name: "Jazz" }],
      recordLabels: [{ name: "Tempo" }],
    }),
    "Jazz · Tempo",
  )
})

test("Made for you requires the signed-in owner even with admin visibility", () => {
  const mix = { id: "own", name: "Daily Mix", comment: "nb1:daily", owner: "admin" }
  const visible = [
    mix,
    { ...mix, id: "shared", owner: "other" },
    { ...mix, id: "unknown", owner: undefined },
    { ...mix, id: "manual", comment: "" },
    { ...mix, id: "case", owner: "Admin" },
  ]
  assert.deepEqual(personalMixes(visible, " admin "), [mix])
  assert.deepEqual(personalMixes(visible, ""), [])
  assert.equal(visible.length, 5)
})

test("album grids order releases by date, keep ties stable and put unknown dates last", () => {
  const albums = [
    { id: "a", name: "Unknown" },
    { id: "b", name: "Older", originalReleaseDate: { year: 2009 } },
    { id: "c", name: "First", releaseDate: { year: 2025, month: 7, day: 1 } },
    { id: "d", name: "Later", releaseDate: { year: 2025, month: 7, day: 3 } },
    { id: "e", name: "New", year: 2026 },
    { id: "f", name: "New too", year: 2026 },
  ]
  assert.deepEqual(
    newestFirst(albums).map((a) => a.id),
    ["e", "f", "d", "c", "b", "a"],
  )
  assert.equal(albums[0].id, "a")
})
