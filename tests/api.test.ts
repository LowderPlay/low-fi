import { test } from "node:test"
import assert from "node:assert/strict"
import { apiNotice, skipThreshold } from "../src/shared/api"

test("cached refresh suppresses only connectivity notices, independent of wording", () => {
  const offline = { kind: "connection", message: "Reconnect and try again." }
  assert.equal(apiNotice(offline, true), undefined)
  assert.equal(apiNotice(offline, false), offline.message)
  const denied = { kind: "request", message: "Cannot reach this item. Check your account." }
  assert.equal(apiNotice(denied, true), denied.message)
})

test("unexpected errors do not expose infrastructure details", () => {
  for (const error of [null, new Error("private"), { kind: "unknown", message: "private" }]) {
    assert.equal(apiNotice(error, true), "Could not finish that action. Try again.")
  }
})

test("skip preferences restore supported times and recover from missing or invalid values", () => {
  for (const value of [null, "", "0", "bogus", "2.5", "121"]) assert.equal(skipThreshold(value), 15)
  for (const seconds of [1, 10, 30, 120]) assert.equal(skipThreshold(String(seconds)), seconds)
})
