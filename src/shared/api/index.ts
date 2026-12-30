import { invoke } from "@tauri-apps/api/core"
import { listen } from "@tauri-apps/api/event"

export const onMediaChange = (refresh: (account: string) => void) =>
  listen<string>("media-changed", ({ payload }) => refresh(payload))

export const api = <T>(method: string, params: object = {}) =>
  invoke<T>("api", { method, params }).catch((error) => {
    if (error?.kind === "connection" && method !== "ping" && typeof window !== "undefined")
      window.dispatchEvent(new Event("lowfi-disconnected"))
    throw error
  })
export const files = <T = void>(action: string, ids: string[] = [], limit?: number) =>
  invoke<T>("files", { action, ids, limit })
export const download = (id: string, bitrate: number) =>
  invoke<void>("files", { action: "download", ids: [id], bitrate })
export const setQuality = (bitrate: number) =>
  invoke<void>("files", { action: "quality", ids: [], bitrate })
export const disconnect = (forget: boolean) => invoke<void>("disconnect", { forget })

export const playback = <T>(account: string, command: object) =>
  invoke<T>("playback", { account, command })
export const skipThresholds = [1, 3, 5, 10, 15, 20, 30, 45, 60, 90, 120]
export function skipThreshold(stored: string | null) {
  const seconds = Number(stored)
  return skipThresholds.includes(seconds) ? seconds : 15
}
export type Engine = { id: string; label: string }
export type Device = {
  heard?: number
  run?: number
  play?: { key: string; id: string; time: number }
  favoriteRevision: number
  playing: boolean
  speed: number
  id?: string
  position: number
  duration: number
  ended: boolean
  cellular: boolean
  connected: boolean
  error?: string
}
export type NativeTrack = {
  id: string
  songId: string
  account?: string
  run: number
  title: string
  artist?: string
  url: string
}
export const native = (
  action: string,
  tracks?: NativeTrack[] | { id: string }[],
  position?: number,
  paused?: boolean,
) => invoke<Device>("audio", { action, tracks, position, paused })
export const historyCommand = (
  history: { account: string; enabled: boolean } | { account: string; ack: string },
) => invoke<Device>("audio", { action: "history", history })
export const scrobble = (account: string, id: string, time: number) =>
  api<void>("scrobble", { account, id, time }).catch((error) => {
    if (error?.kind !== "missingTrack") throw error
    console.warn("Skipping a play for a track removed from the server")
  })
export type Account = { base: string; user: string; remember: boolean }
export type Session = { android: boolean; online: boolean; saved: boolean; key: string }
export function connect(account: Account, password?: string) {
  return invoke<Session>("connect", { ...account, password })
}

export function apiNotice(error: unknown, hasCachedCatalog = false) {
  if (
    error &&
    typeof error === "object" &&
    "kind" in error &&
    (error.kind === "connection" || error.kind === "request") &&
    "message" in error &&
    typeof error.message === "string"
  ) {
    if (hasCachedCatalog && error.kind === "connection") return
    return error.message
  }
  return "Could not finish that action. Try again."
}
