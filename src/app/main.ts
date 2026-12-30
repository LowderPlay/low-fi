import { mount } from "svelte"
import { ListeningPage } from "../pages/listening"
import "@fontsource-variable/manrope"
import "./style.css"
mount(ListeningPage, { target: document.getElementById("app")! })

window.addEventListener(
  "pointerdown",
  () => document.documentElement.classList.add("pointer"),
  true,
)
window.addEventListener("keydown", () => document.documentElement.classList.remove("pointer"), true)
