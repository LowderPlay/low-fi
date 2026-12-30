import { test } from "node:test"
import assert from "node:assert/strict"
import { apiNotice } from "../src/shared/api"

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
