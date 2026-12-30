import { unique, type Song, type Status } from "../../../entities/music"

export type DownloadPlan = {
  manual: Song[]
  excluded: string[]
  automatic: boolean
  paused: boolean
  wifi: number
  mobile: number
}

export const newPlan = (): DownloadPlan => ({
  manual: [],
  excluded: [],
  automatic: false,
  paused: false,
  wifi: 0,
  mobile: -1,
})

export function pendingDownloads(plan: DownloadPlan, favorites: Song[], status: Status) {
  const excluded = new Set(plan.excluded)
  const automatic = plan.automatic ? favorites.filter((song) => !excluded.has(song.id)) : []
  return unique([...plan.manual, ...automatic]).filter((song) => status[song.id] !== "downloaded")
}

export function downloadPolicy(plan: DownloadPlan, online: boolean, cellular: boolean) {
  const rate = cellular ? plan.mobile : plan.wifi
  if (plan.paused) return "Paused"
  if (!online) return "Waiting for connection"
  if (rate < 0) return cellular ? "Waiting for Wi-Fi" : "Waiting for mobile data"
  return rate
}
