import { test } from "node:test"
import assert from "node:assert/strict"
import { DesktopPlays, Scrobbler } from "../src/features/scrobbling"

const play = { key: "first", id: "song", time: 1700000000123 }
function storage() {
  const rows = new Map<string, string>()
  return {
    getItem: (key: string) => rows.get(key) ?? null,
    setItem: (key: string, value: string) => rows.set(key, value),
    removeItem: (key: string) => rows.delete(key),
  }
}
function ranges(...times: [number, number][]): TimeRanges {
  return { length: times.length, start: (i) => times[i][0], end: (i) => times[i][1] }
}

test("seek gaps and skips do not count, half a song qualifies once across restart", () => {
  const store = storage()
  const plays = new DesktopPlays("one", store)
  plays.begin(play)
  plays.progress(100, ranges([0, 5], [90, 100]))
  assert.equal(plays.next, undefined)
  plays.progress(100, ranges([0, 40], [90, 100]))
  plays.progress(100, ranges([0, 100]))
  assert.deepEqual(plays.next, play)
  assert.equal(new DesktopPlays("two", store).next, undefined)
  const restored = new DesktopPlays("one", store)
  assert.deepEqual(restored.next, play)
  restored.acknowledge(play.key)
  restored.begin(play)
  restored.progress(100, ranges([50, 100]))
  assert.equal(restored.next, undefined)
})

test("four minutes qualifies a long track and disabling clears offline plays", () => {
  const store = storage()
  const plays = new DesktopPlays("one", store)
  plays.begin(play)
  plays.progress(900, ranges([0, 239]))
  assert.equal(plays.next, undefined)
  plays.progress(900, ranges([0, 240]))
  assert.deepEqual(plays.next, play)
  plays.clear()
  plays.progress(900, ranges([0, 500]))
  assert.equal(plays.next, undefined)
  assert.equal(new DesktopPlays("one", store).next, undefined)
})

test("failed sync retains original times, concurrent polls submit once, separate occurrences count", async (t) => {
  t.mock.timers.enable({ apis: ["Date"], now: 1700000000123 })
  const plays = new DesktopPlays("one", storage())
  const second = { ...play, key: "second", time: play.time + 50000 }
  for (const item of [play, second]) {
    plays.begin(item)
    plays.progress(40, ranges([0, 20]))
  }
  const requests: (typeof play)[] = []
  const sender = new Scrobbler(
    async (item) => {
      requests.push(item)
      if (requests.length === 1) throw new Error("offline")
    },
    async (key) => plays.acknowledge(key),
  )
  await sender.send(plays.next)
  await sender.send(plays.next)
  assert.deepEqual(requests, [play])
  assert.equal(sender.retryAt, Date.now() + 60000)
  t.mock.timers.tick(60000)
  await Promise.all([sender.send(plays.next), sender.send(plays.next)])
  await sender.send(plays.next)
  assert.deepEqual(requests, [play, play, second])
  assert.equal(sender.retryAt, undefined)
  assert.equal(plays.next, undefined)
  sender.close()
  await sender.send(play)
  assert.equal(requests.length, 3)
})

test("a delayed server response cannot restore history after opting out", async () => {
  const store = storage()
  const plays = new DesktopPlays("one", store)
  plays.begin(play)
  plays.progress(40, ranges([0, 20]))
  const sender = new Scrobbler(
    async () => {},
    async (key) => plays.acknowledge(key),
  )
  const sending = sender.send(plays.next)
  sender.close()
  plays.clear()
  await sending
  assert.equal(new DesktopPlays("one", store).next, undefined)
})
