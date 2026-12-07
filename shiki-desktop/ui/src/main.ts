import { mount } from "svelte";
import "./app.css";
import App from "./App.svelte";

// Paint the last known palette before Svelte mounts: the real theme arrives
// over IPC a few frames later, and without this every launch flashed the
// fallback gruvbox background first (very visible for light or colorful
// themes). App refreshes the cache whenever the theme actually changes.
try {
  const cached = localStorage.getItem("shiki.theme-css");
  if (cached) {
    const style = document.createElement("style");
    style.setAttribute("data-shiki-theme", "cached");
    style.textContent = cached;
    document.head.appendChild(style);
    const bg = /--bg:([^;]+);/.exec(cached)?.[1];
    if (bg) document.querySelector('meta[name="theme-color"]')?.setAttribute("content", bg);
  }
} catch {
  // localStorage can be disabled; a one-frame flash isn't worth failing over.
}

const app = document.getElementById("app");
if (!app) throw new Error("#app root element missing from index.html");

mount(App, { target: app });
