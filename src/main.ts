import { createApp } from "vue";
import { createPinia } from "pinia";
import { i18n } from "./i18n";
import App from "./App.vue";
import { api } from "./api";
import "@fontsource-variable/geist";
import "@fontsource-variable/geist-mono";
import "./style.css";
import "./palettes.css";
import "./theme";
import "./tooltip";

/** Uncaught errors and rejected promises go to the backend's log file. */
function logUncaught() {
  window.addEventListener("error", (e) => {
    void api.logFrontend("error", `uncaught: ${e.message} at ${e.filename}:${e.lineno}:${e.colno}`);
  });
  window.addEventListener("unhandledrejection", (e) => {
    const r: unknown = e.reason;
    void api.logFrontend("error", `unhandled rejection: ${r instanceof Error ? (r.stack ?? r.message) : String(r)}`);
  });
}

async function boot() {
  // In a plain browser during development there is no Tauri backend; use recorded data.
  if (import.meta.env.DEV && !("__TAURI_INTERNALS__" in window)) {
    const { installMockIpc } = await import("./dev/mock-ipc");
    installMockIpc();
  }
  logUncaught();
  createApp(App).use(createPinia()).use(i18n).mount("#app");
}

void boot();
