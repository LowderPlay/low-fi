import { readdirSync, readFileSync } from "node:fs"
import { dirname, join, relative, sep } from "node:path"
import { parse } from "svelte/compiler"
import ts from "typescript"

const layers = ["app", "pages", "widgets", "features", "entities", "shared"]

function scripts(file) {
  const source = readFileSync(join("src", file), "utf8")
  if (!file.endsWith(".svelte")) return [source]
  const { module, instance } = parse(source, { modern: true })
  return [module, instance]
    .filter(Boolean)
    .map(({ content }) => source.slice(content.start, content.end))
}

function allowed(file, specifier) {
  if (!specifier.startsWith(".")) return true
  const [layer, slice] = file.split(sep)
  const target = relative("src", join("src", dirname(file), specifier))
  const [other, name, ...internal] = target.split(sep)
  if (layer === other) return layer === "app" || layer === "shared" || slice === name
  if (layers.indexOf(other) <= layers.indexOf(layer)) return false
  return other === "shared" || (name && !internal.length)
}

for (const file of readdirSync("src", { recursive: true })) {
  if (!/\.(ts|svelte)$/.test(file)) continue
  if (!layers.includes(file.split(sep)[0])) throw new Error(`Unknown FSD layer in ${file}`)
  for (const script of scripts(file)) {
    for (const { fileName } of ts.preProcessFile(script).importedFiles) {
      if (!allowed(file, fileName)) {
        console.error(`${file} cannot import ${fileName}. Use a lower layer's public API.`)
        process.exitCode = 1
      }
    }
  }
}
