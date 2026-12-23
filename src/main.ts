import { createApp } from "vue";
import type { Pinia } from "pinia";
import { createPinia } from "pinia";
import { i18n } from "./i18n";
import App from "./App.vue";
import "@fontsource-variable/geist";
import "@fontsource-variable/geist-mono";
import "./style.css";
import "./palettes.css";
import "./theme";
import "./tooltip";
import { errorTrace } from "./feedback";
import { useAppVM } from "@/viewmodels/app";

/** Uncaught errors and rejected promises go to the backend's log file, and can be reported. */
function logUncaught(pinia: Pinia) {
  const record = (message: string) => useAppVM(pinia).feedback.logUncaught(message);
  window.addEventListener("error", (e) => {
    // Vue throws errors on from its own code, so the event's place is Vue's; the trace has the real one.
    record(e.error ? `uncaught: ${errorTrace(e.error)}` : `uncaught: ${e.message} at ${e.filename}:${e.lineno}:${e.colno}`);
  });
  window.addEventListener("unhandledrejection", (e) => {
    record(`unhandled rejection: ${errorTrace(e.reason)}`);
  });
}

async function boot() {
  // In a plain browser during development there is no Tauri backend; use recorded data.
  if (import.meta.env.DEV && !("__TAURI_INTERNALS__" in window)) {
    const { installMockIpc } = await import("./dev/mock-ipc");
    installMockIpc();
  }
  const pinia = createPinia();
  logUncaught(pinia);
  createApp(App).use(pinia).use(i18n).mount("#app");
}

void boot();
