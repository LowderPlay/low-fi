export function legible(hex: string) {
  const rgb = hex
    .replace("#", "")
    .match(/../g)
    ?.slice(-3)
    .map((n) => parseInt(n, 16)) || [255, 147, 103]
  const [r, g, b] = rgb.map((c) => (c / 255) ** 2.2)
  const lift = Math.max(0, 0.52 - (0.21 * r + 0.72 * g + 0.07 * b))
  return "rgb(" + rgb.map((c) => Math.round(c + (255 - c) * lift)).join(",") + ")"
}
export async function accent(url: string, unavailable: () => void) {
  const image = new Image()
  image.crossOrigin = "anonymous"
  image.onerror = unavailable
  image.src = url
  await image.decode()
  const canvas = document.createElement("canvas")
  canvas.width = canvas.height = 16
  const ctx = canvas.getContext("2d")!
  ctx.drawImage(image, 0, 0, 16, 16)
  const pixels = ctx.getImageData(0, 0, 16, 16).data
  let sum = 0
  const channels = [0, 0, 0]
  for (let i = 0; i < pixels.length; i += 4) {
    const rgb = pixels.slice(i, i + 3)
    const weight = (Math.max(...rgb) - Math.min(...rgb)) ** 2
    rgb.forEach((v, j) => (channels[j] += v * weight))
    sum += weight
  }
  if (!sum) throw Error("Neutral cover")
  return legible(
    channels
      .map((c) =>
        Math.round(c / sum)
          .toString(16)
          .padStart(2, "0"),
      )
      .join(""),
  )
}
