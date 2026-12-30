import { invoke } from "@tauri-apps/api/core"
import type { Song } from "./domain"
export const api = <T>(method: string, params: object = {}) => invoke<T>("api", { method, params })
export const files = <T = void>(action: string, ids: string[] = [], limit?: number) =>
  invoke<T>("files", { action, ids, limit })
export type Device = {
  favoriteRevision: number
  playing: boolean
  id?: string
  position: number
  duration: number
  ended: boolean
  cellular: boolean
  connected: boolean
  error?: string
}
export type NativeTrack = Pick<Song, "title" | "artist" | "id"> & { url: string; songId: string }
export const native = (
  action: string,
  tracks?: NativeTrack[] | { id: string }[],
  position?: number,
  paused?: boolean,
) => invoke<Device>("audio", { action, tracks, position, paused })
export type Account = { base: string; user: string; remember: boolean }
export type Session = { android: boolean; online: boolean; saved: boolean; key: string }
export function connect(account: Account, password?: string) {
  return invoke<Session>("connect", { ...account, password })
}
