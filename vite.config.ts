import { defineConfig } from "vite"
import { svelte } from "@sveltejs/vite-plugin-svelte"
import { version } from "./src-tauri/tauri.conf.json"
export default defineConfig({
  define: { "import.meta.env.VITE_APP_VERSION": JSON.stringify(version) },
  plugins: [svelte()],
  server: {
    port: 1420,
    strictPort: true,
    host: process.env.TAURI_DEV_HOST || "127.0.0.1",
    watch: { ignored: ["**/src-tauri/**"] },
  },
  build: { target: "es2021" },
})
