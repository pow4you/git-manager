import { createApp } from "vue";
import App from "./App.vue";
import "./style.css";
import "./theme";

async function boot() {
  // In a plain browser during development there is no Tauri backend; use recorded data.
  if (import.meta.env.DEV && !("__TAURI_INTERNALS__" in window)) {
    const { installMockIpc } = await import("./dev/mock-ipc");
    installMockIpc();
  }
  createApp(App).mount("#app");
}

void boot();
