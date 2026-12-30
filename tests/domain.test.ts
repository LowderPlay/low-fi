import { test } from "node:test"
import assert from "node:assert/strict"
import { activeLine, clock, instantMix, searchSongs, sourceLabel } from "../src/entities/music"
import { advance, move, playable, empty, entry } from "../src/features/queue"
const [first, missing, copy, last] = ["a", "b", "a", "c"].map((id) => entry({ id, title: id }))
test("offline advance preserves skipped songs and duplicate occurrences", () => {
  const q = { ...empty(), now: first, next: [missing, copy, last] }
  const ready = playable(q.next, false, { a: "cached", c: "downloaded" })
  const after = advance(q, ready[0].key)
  assert.equal(after.now, copy)
  assert.deepEqual(after.next, [missing, last])
  assert.deepEqual(after.past, [first])
  assert.deepEqual(playable(after.next, true, {}), [missing, last])
  assert.deepEqual(playable(after.next, false, {}), [])
})
test("reordering preserves the old snapshot and occurrence identities", () => {
  const before = [first, missing, copy, last]
  const after = move(before, 3, 0)
  assert.deepEqual(after, [last, first, missing, copy])
  assert.equal(before[0], first)
})
test("lyrics respect signed offsets and gaps when seeking", () => {
  const l = {
    synced: true,
    offset: 200,
    line: [
      { value: "a", start: 500, end: 900 },
      { value: "b", start: 1200 },
    ],
  }
  assert.equal(activeLine(l, 1), 1)
  assert.equal(activeLine(l, 0.8), -1)
  assert.equal(activeLine(l, 0.3), 0)
  assert.equal(activeLine({ ...l, synced: false }, 1), -1)
  assert.equal(clock(232), "3:52")
})

import { legible } from "../src/shared/lib/theme"
test("manual colors and sampled RGB both produce a usable accent", () => {
  assert.equal(legible("#ff9367"), legible("ff9367"))
  assert.doesNotMatch(legible("#ff9367"), /NaN/)
})

import { enqueue, type Queue } from "../src/features/queue"

test("autoplay preserves explicit duplicates, source and ordering until a suggestion begins", () => {
  const q: Queue = {
    ...empty(),
    name: "Roadside",
    source: { kind: "Playlist", id: "road" },
    now: first,
    next: [missing, copy],
  }
  const auto = { ...entry(last.song), autoplay: true as const }
  assert.deepEqual(
    enqueue([{ ...auto, autoplay: undefined, suggested: true }], first, false)[0],
    first,
  )
  const manual = entry(last.song)
  const next = enqueue([...q.next, auto], manual, false)
  assert.deepEqual(next, [missing, copy, manual, auto])
  assert.deepEqual(enqueue(next, first, true), [first, ...next])
  const active = advance({ ...q, next }, missing.key)
  assert.deepEqual(active.source, q.source)
  assert.equal(active.name, "Roadside")
  const radio = advance(active, auto.key)
  assert.equal(radio.name, "Autoplay")
  assert.equal(radio.source, undefined)
  assert.deepEqual(radio.next, [copy, manual])
})

import { selectEntry, removeEntry } from "../src/features/queue"

test("queue selection moves forward and backward without rearranging duplicate tracks", () => {
  const q = { ...empty(), now: first, next: [missing, copy, last] }
  const forward = selectEntry(q, copy.key)
  assert.deepEqual(forward.past, [first, missing])
  assert.equal(forward.now, copy)
  assert.deepEqual(forward.next, [last])
  assert.deepEqual(selectEntry(forward, first.key), q)
  assert.equal(selectEntry(q, "stale"), q)
})
test("undo restores the selected occurrence around the live cursor and keeps later additions", () => {
  const q = { ...empty(), now: first, next: [missing, copy, last] }
  const change = removeEntry(q, copy.key)!
  assert.deepEqual(change.queue.next, [missing, last])
  const extra = entry(last.song)
  const moved = selectEntry({ ...change.queue, next: [...change.queue.next, extra] }, last.key)
  const restored = change.restore(moved)
  assert.deepEqual(restored.past, [first, missing, copy])
  assert.equal(restored.now, last)
  assert.deepEqual(restored.next, [extra])
  assert.equal(change.restore(restored), restored)
  assert.equal(removeEntry(restored, last.key), undefined)
  const previous = removeEntry(restored, first.key)!
  assert.deepEqual(previous.restore(previous.queue), restored)
  assert.equal(change.restore(empty()).now, undefined)
})

test("instant mixes are playable immediately and never repeat the seed in the recommendations", () => {
  assert.deepEqual(instantMix(first.song).tracks, [first.song])
  const mix = instantMix(first.song, [last.song, copy.song, last.song, missing.song])
  assert.deepEqual(mix.tracks, [first.song, last.song, missing.song])
  assert.notEqual(mix.id, first.song.id)
})

test("equivalent search matches favor the library while Play next and offline repeats keep their source", () => {
  const song = { id: "ext-ytmusic-song-long-id", title: "Lanterns", artist: "Nightfall" }
  const external = { ...song, origin: { kind: "external", provider: "YouTube Music" } } as const
  const live = { ...external, id: "live", title: "Lanterns (Live)" }
  const library = { ...song, id: "local", origin: { kind: "library" } } as const
  assert.deepEqual(searchSongs([external, live, library]), [library, live, external])
  assert.equal(sourceLabel(entry(song).song.origin), undefined)
  assert.equal(sourceLabel(library.origin), undefined)
  assert.equal(sourceLabel({ kind: "external" }), "External track")
  const q = { ...empty(), now: first, next: [entry(external), entry(external)] }
  const restored = JSON.parse(JSON.stringify(q))
  const ready = playable(restored.next, false, { [external.id]: "downloaded" })
  const after = advance(restored, ready[0].key)
  assert.equal(sourceLabel(after.now?.song.origin), "External track, YouTube Music")
  assert.equal(after.next[0].song.id, external.id)
  assert.notEqual(after.now?.key, after.next[0].key)
})
