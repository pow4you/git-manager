import { createApp } from "vue";
import { createPinia } from "pinia";
import { i18n } from "./i18n";
import App from "./App.vue";
import "@fontsource-variable/geist";
import "@fontsource-variable/geist-mono";
import "./style.css";
import "./theme";
import "./tooltip";

async function boot() {
  // In a plain browser during development there is no Tauri backend; use recorded data.
  if (import.meta.env.DEV && !("__TAURI_INTERNALS__" in window)) {
    const { installMockIpc } = await import("./dev/mock-ipc");
    installMockIpc();
  }
  createApp(App).use(createPinia()).use(i18n).mount("#app");
}

void boot();
