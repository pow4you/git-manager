import { createApp } from "vue";
import type { Pinia } from "pinia";
import { createPinia } from "pinia";
import { i18n } from "./i18n";
import App from "./App.vue";
import { api } from "./api";
import { useFeedbackStore } from "./stores/feedback";
import "@fontsource-variable/geist";
import "@fontsource-variable/geist-mono";
import "./style.css";
import "./palettes.css";
import "./theme";
import "./tooltip";

/** Uncaught errors and rejected promises go to the backend's log file, and can be reported. */
function logUncaught(pinia: Pinia) {
  const record = (message: string) => {
    void api.logFrontend("error", message);
    useFeedbackStore(pinia).recordError(message, "uncaught");
  };
  window.addEventListener("error", (e) => {
    record(`uncaught: ${e.message} at ${e.filename}:${e.lineno}:${e.colno}`);
  });
  window.addEventListener("unhandledrejection", (e) => {
    const r: unknown = e.reason;
    record(`unhandled rejection: ${r instanceof Error ? (r.stack ?? r.message) : String(r)}`);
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
