// Gateway: the operating system through Tauri's plugins: the file manager, URLs, file pickers.
// Every group's view-model may call this one.
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import { openUrl, revealItemInDir } from "@tauri-apps/plugin-opener";

export const platformApi = {
  /** Shows the file or folder in the system's file manager. */
  reveal: (path: string) => revealItemInDir(path),
  /** Opens a web page in the default browser. */
  openUrl: (url: string) => openUrl(url),
  /** Lets the user pick files; their paths, or null when cancelled. */
  pickFiles: async (title: string): Promise<string[] | null> => {
    const picked = await openDialog({ multiple: true, title });
    if (!picked) return null;
    return Array.isArray(picked) ? picked : [picked];
  },
};
