// Gateway: the operating system through Tauri's plugins: the file manager, URLs, file pickers.
// Every group's view-model may call this one.
import { revealItemInDir } from "@tauri-apps/plugin-opener";

export const platformApi = {
  /** Shows the file or folder in the system's file manager. */
  reveal: (path: string) => revealItemInDir(path),
};
