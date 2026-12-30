import { get, set } from "idb-keyval"
import { files, download } from "../../../shared/api"
import { unique, type Song, type Status } from "../../../entities/music"
import { newPlan, pendingDownloads, downloadPolicy, type DownloadPlan } from "./policy"

interface DownloadHost {
  home: { favorites: Song[] }
  status: Status
  online: boolean
  cellular: boolean
  downloads?: Downloads
  remember(tracks: Song[]): void
  tell(error: unknown): void
  check(): Promise<void>
  loadLyrics(song: Song): Promise<void>
}

export class Downloads {
  plan = $state(newPlan())
  active = $state("")
  errors = $state.raw<Map<string, string>>(new Map())
  pending = $derived.by(() =>
    pendingDownloads(this.plan, this.player.home.favorites, this.player.status),
  )
  ids = $derived(new Set(this.pending.map((s) => s.id)))
  policy = $derived.by(() => downloadPolicy(this.plan, this.player.online, this.player.cellular))
  private canceling = false
  private currentRate = 0
  private constructor(
    private player: DownloadHost,
    readonly key: string,
  ) {}

  static async open(player: DownloadHost, account: string) {
    const queue = new Downloads(player, account + ":downloads")
    queue.plan = (await get<DownloadPlan>(queue.key)) ?? newPlan()
    queue.plan.manual = queue.plan.manual.filter((s) => player.status[s.id] !== "downloaded")
    return queue
  }

  persist() {
    void set(this.key, $state.snapshot(this.plan)).catch(() =>
      this.player.tell("Could not save download settings and queue."),
    )
  }
  enqueue(tracks: Song[]) {
    const add = tracks.filter((s) => this.player.status[s.id] !== "downloaded")
    if (!add.length) return this.player.tell("Already downloaded")
    const ids = new Set(add.map((s) => s.id))
    this.player.remember(add)
    this.plan.manual = unique([...this.plan.manual, ...add])
    this.plan.excluded = this.plan.excluded.filter((id) => !ids.has(id))
    this.errors = new Map([...this.errors].filter(([id]) => !ids.has(id)))
    this.player.tell("Added to download queue")
  }
  cancel(id: string) {
    this.plan.manual = this.plan.manual.filter((s) => s.id !== id)
    if (this.player.home.favorites.some((s) => s.id === id) && !this.plan.excluded.includes(id))
      this.plan.excluded.push(id)
    this.retry(id)
  }
  retry(id?: string) {
    const errors = new Map(this.errors)
    if (id) errors.delete(id)
    else errors.clear()
    this.errors = errors
  }
  async keepLocal(song: Song) {
    try {
      await files("keepLocal", [song.id])
      this.player.remember([song])
      await this.player.check()
    } catch (e) {
      this.player.tell(e)
    }
  }
  async remove(song: Song) {
    try {
      await files("remove", [song.id])
      this.cancel(song.id)
      await this.player.check()
    } catch (e) {
      this.player.tell(e)
    }
  }

  // The effect runs when a queue entry, policy, account or network changes.
  sync() {
    const rate = this.policy
    if (this.active) {
      if (!this.canceling && (rate !== this.currentRate || !this.ids.has(this.active))) {
        this.canceling = true
        void files("cancelDownload", [this.active]).catch((e) => this.player.tell(e))
      }
      return
    }
    if (typeof rate !== "number") return
    const song = this.pending.find((s) => !this.errors.has(s.id))
    if (song) void this.transfer(song, rate)
  }
  private async transfer(song: Song, bitrate: number) {
    this.currentRate = bitrate
    this.active = song.id
    try {
      await download(song.id, bitrate)
      if (this.player.downloads !== this) return
      this.player.status = { ...this.player.status, [song.id]: "downloaded" }
      this.plan.manual = this.plan.manual.filter((s) => s.id !== song.id)
      void this.player.loadLyrics(song)
    } catch (e) {
      if (!this.canceling)
        this.errors = new Map(this.errors).set(
          song.id,
          typeof e === "string" ? e : "Download failed",
        )
    } finally {
      this.canceling = false
      this.active = ""
    }
  }
}
