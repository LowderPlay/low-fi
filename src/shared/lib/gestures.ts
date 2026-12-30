type Direction = "left" | "right" | "up" | "down"
type Gesture = Partial<Record<Direction, () => void>> & { hold?: () => void }

export function direction(x: number, y: number): Direction | undefined {
  if (Math.max(Math.abs(x), Math.abs(y)) < 9) return
  if (Math.abs(x) > Math.abs(y) * 1.5) return x > 0 ? "right" : "left"
  if (Math.abs(y) > Math.abs(x) * 1.5) return y > 0 ? "down" : "up"
}

export function reduced() {
  return matchMedia("(prefers-reduced-motion: reduce)").matches
}

export function reveal(_key: string) {
  return (node: HTMLElement) => {
    if (!reduced())
      node.animate(
        [
          { opacity: 0.45, translate: "0 8px" },
          { opacity: 1, translate: "0 0" },
        ],
        { duration: 180, easing: "ease-out" },
      )
  }
}

export function gesture(actions: Gesture) {
  return (node: HTMLElement) => {
    let x = 0,
      y = 0,
      distance = 0,
      timer = 0
    let active = false,
      held = false
    let axis: Direction | undefined
    let surface = node
    let bounce: Animation | undefined
    function reset() {
      clearTimeout(timer)
      active = false
      held = false
      axis = undefined
      distance = 0
      if (!surface.style.translate) return
      const from = surface.style.translate
      surface.style.removeProperty("translate")
      surface.classList.remove("dragging", "armed")
      if (!reduced())
        bounce = surface.animate([{ translate: from }, { translate: "0 0" }], {
          duration: 190,
          easing: "cubic-bezier(.2,.8,.25,1)",
        })
    }
    function start(e: TouchEvent) {
      reset()
      if (
        e.touches.length !== 1 ||
        !(e.target instanceof Element) ||
        e.target.closest("input,select,.grip")
      )
        return
      x = e.touches[0].clientX
      y = e.touches[0].clientY
      if (x < 22 || x > innerWidth - 22) return
      active = true
      if (actions.hold && !e.target.closest("a"))
        timer = window.setTimeout(() => {
          held = true
          actions.hold?.()
        }, 480)
    }
    function move(e: TouchEvent) {
      if (!active || held) return
      if (e.touches.length !== 1 || !e.cancelable) return reset()
      const dx = e.touches[0].clientX - x,
        dy = e.touches[0].clientY - y
      if (!axis) {
        if (Math.max(Math.abs(dx), Math.abs(dy)) < 9) return
        clearTimeout(timer)
        axis = direction(dx, dy)
        if (!axis || !actions[axis]) return reset()
        if (
          axis === "up" &&
          node.matches(".scroll") &&
          node.scrollTop + node.clientHeight < node.scrollHeight - 1
        )
          return reset()
        if (axis === "down" && (node.closest(".scroll")?.scrollTop || node.scrollTop))
          return reset()
        surface = axis === "down" ? node.closest<HTMLElement>(".player") || node : node
        bounce?.cancel()
      }
      e.preventDefault()
      const horizontal = axis === "right" || axis === "left"
      const sign = axis === "right" || axis === "down" ? 1 : -1
      distance = Math.max(0, sign * (horizontal ? dx : dy))
      const offset = sign * Math.min(distance, 68 + Math.sqrt(Math.max(0, distance - 68)) * 3)
      surface.style.translate = horizontal ? offset + "px 0" : "0 " + offset + "px"
      surface.classList.add("dragging")
      surface.classList.toggle("armed", distance >= 56)
    }
    function end(e: TouchEvent) {
      if (!active) return
      if ((held || axis) && e.cancelable) e.preventDefault()
      const run = axis && distance >= 56 ? actions[axis] : undefined
      reset()
      run?.()
    }
    node.addEventListener("touchstart", start, { passive: true })
    node.addEventListener("touchmove", move, { passive: false })
    node.addEventListener("touchend", end, { passive: false })
    node.addEventListener("touchcancel", reset)
    return () => {
      clearTimeout(timer)
      node.removeEventListener("touchstart", start)
      node.removeEventListener("touchmove", move)
      node.removeEventListener("touchend", end)
      node.removeEventListener("touchcancel", reset)
    }
  }
}
