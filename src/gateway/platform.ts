// Gateway: the operating system through Tauri's plugins: the file manager, URLs, file pickers,
// folders dropped on the window, the window's theme and zoom.
// Every group's view-model may call this one.
import { documentDir, join } from "@tauri-apps/api/path";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { getCurrentWindow } from "@tauri-apps/api/window";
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
  /** Lets the user pick a folder, starting in `start`; its path, or null when cancelled. */
  pickFolder: async (title: string, start?: string): Promise<string | null> => {
    const picked = await openDialog({ directory: true, title, defaultPath: start || undefined });
    return typeof picked === "string" ? picked : null;
  },
  /** A folder inside the user's Documents folder, e.g. Documents/GitHub. */
  inDocuments: async (name: string) => join(await documentDir(), name),
  /**
   * Folders dragged over the window: `over` while they are, then `dropped` with their paths.
   * Resolves to the function that stops listening.
   */
  onFolderDrop: (over: (yes: boolean) => void, dropped: (paths: string[]) => void) =>
    getCurrentWebview().onDragDropEvent((e) => {
      const p = e.payload;
      if (p.type === "enter" || p.type === "over") over(true);
      else if (p.type === "leave") over(false);
      else {
        over(false);
        dropped(p.paths);
      }
    }),
  /** The native window's light or dark theme; null follows the system. */
  setWindowTheme: async (theme: "light" | "dark" | null) => getCurrentWindow().setTheme(theme),
  /** Scales the whole window's content, like a browser's page zoom. */
  setZoom: async (level: number) => getCurrentWebview().setZoom(level),
};
