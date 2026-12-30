export type Play = { key: string; id: string; time: number }

export class DesktopPlays {
  private readonly name: string
  private pending: Play[]
  private last?: string
  private start?: Play

  constructor(
    account: string,
    private storage: Pick<Storage, "getItem" | "setItem" | "removeItem">,
  ) {
    this.name = account + ":scrobbles"
    const saved = JSON.parse(storage.getItem(this.name) || "{}")
    this.pending = saved.pending ?? []
    this.last = saved.last
  }

  begin(play: Play) {
    this.start = play
  }

  progress(duration: number, played: TimeRanges) {
    if (
      !this.start ||
      this.start.key === this.last ||
      !(duration > 0) ||
      !Number.isFinite(duration)
    )
      return
    let seconds = 0
    for (let i = 0; i < played.length; i++) seconds += played.end(i) - played.start(i)
    if (seconds < Math.min(duration / 2, 240)) return
    this.last = this.start.key
    this.pending.push(this.start)
    this.save()
  }

  get next() {
    return this.pending[0]
  }

  acknowledge(key: string) {
    if (this.next?.key !== key) return
    this.pending.shift()
    this.save()
  }

  clear() {
    this.start = undefined
    this.pending = []
    this.last = undefined
    this.storage.removeItem(this.name)
  }

  private save() {
    this.storage.setItem(this.name, JSON.stringify({ pending: this.pending, last: this.last }))
  }
}

export class Scrobbler {
  private state: "ready" | "sending" | "closed" | { retryAt: number; submitted?: string } = "ready"
  constructor(
    private submit: (play: Play) => Promise<void>,
    private acknowledge: (key: string) => Promise<void>,
  ) {}

  close() {
    this.state = "closed"
  }

  async send(play?: Play) {
    if (
      !play ||
      this.state === "closed" ||
      this.state === "sending" ||
      (typeof this.state === "object" && Date.now() < this.state.retryAt)
    )
      return
    let submitted = typeof this.state === "object" ? this.state.submitted : undefined
    this.state = "sending"
    try {
      if (submitted !== play.key) await this.submit(play)
      submitted = play.key
      if (this.closed()) return
      await this.acknowledge(play.key)
      if (!this.closed()) this.state = "ready"
    } catch (error) {
      console.warn("Could not sync play history", error)
      if (!this.closed()) this.state = { retryAt: Date.now() + 60000, submitted }
    }
  }

  get retryAt() {
    return typeof this.state === "object" ? this.state.retryAt : undefined
  }

  private closed() {
    return this.state === "closed"
  }
}
