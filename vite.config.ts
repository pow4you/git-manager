import { defineConfig } from "vite";
import type { Plugin } from "vite";
import vue from "@vitejs/plugin-vue";
import tailwindcss from "@tailwindcss/vite";
// @ts-expect-error type error without @types/node package
import process from "node:process";
// @ts-expect-error type error without @types/node package
import fs from "node:fs";
// @ts-expect-error type error without @types/node package
import path from "node:path";
// @ts-expect-error type error without @types/node package
import { execFileSync } from "node:child_process";
const host = process.env.TAURI_DEV_HOST;

/**
 * In development the app often manages its own repository, and its dev server builds from that
 * same work tree. A merge, rebase or cherry-pick that stops on conflicts leaves conflict markers
 * in the sources; compiling them broke the running UI just when its Continue and Abort buttons
 * were needed. So file changes are held back while git is busy (a lock or an operation in
 * progress) or while a file still has conflict markers, and passed on once git is done.
 */
function holdDuringGitOperations(): Plugin {
  let gitDir: string | null = null;
  try {
    gitDir = path.resolve(execFileSync("git", ["rev-parse", "--git-dir"], { encoding: "utf8" }).trim());
  } catch {
    /* Not a repository: nothing to hold. */
  }
  const STATE = ["index.lock", "MERGE_HEAD", "CHERRY_PICK_HEAD", "REVERT_HEAD", "rebase-merge", "rebase-apply"];
  const busy = () => gitDir !== null && STATE.some((name) => fs.existsSync(path.join(gitDir as string, name)));
  const hasMarkers = (file: string) => {
    try {
      const text: string = fs.readFileSync(file, "utf8");
      return /^<{7} /m.test(text) && /^>{7} /m.test(text);
    } catch {
      return false;
    }
  };

  return {
    name: "hold-during-git-operations",
    apply: "serve",
    configureServer(server) {
      // The watcher is an EventEmitter; its type here does not show emit (no @types/node).
      const watcher = server.watcher as unknown as { emit: (event: string, ...args: unknown[]) => boolean };
      const log = server.config.logger;
      const emit = watcher.emit.bind(watcher);
      /** Held files and the event to pass on for each ("add" stays "add" when changed again). */
      const held = new Map<string, string>();
      let timer: ReturnType<typeof setTimeout> | undefined;

      const release = () => {
        timer = undefined;
        if (!busy()) {
          for (const [file, event] of held) {
            if (event !== "unlink" && hasMarkers(file)) continue;
            held.delete(file);
            emit(event, file);
          }
          if (!held.size) log.info("git is done: passing on the held file changes.", { timestamp: true });
        }
        if (held.size) timer = setTimeout(release, 300);
      };

      watcher.emit = (event: string, file: unknown, ...rest: unknown[]) => {
        const watched = event === "change" || event === "add" || event === "unlink";
        if (watched && typeof file === "string" && (held.has(file) || busy() || hasMarkers(file))) {
          if (!held.size) log.warn("git is busy or a file has conflict markers: holding file changes until it is done.", { timestamp: true });
          held.set(file, held.get(file) === "add" && event === "change" ? "add" : event);
          timer ??= setTimeout(release, 300);
          return true;
        }
        return emit(event, file, ...rest);
      };
    },
  };
}

/**
 * File type icons from material-icon-theme. The manifest becomes a compact lookup
 * (`virtual:file-icons`), and the SVGs are served from /file-icons/ in dev and emitted as
 * assets in the build, so each icon loads only when a file of that type is shown.
 */
function fileIcons(): Plugin {
  const root = path.resolve("node_modules/material-icon-theme");
  const manifest = JSON.parse(fs.readFileSync(path.join(root, "dist/material-icons.json"), "utf8"));
  const svg = (id: string): string => path.basename(manifest.iconDefinitions[id]?.iconPath ?? "file.svg", ".svg");
  // File names and extensions match case-insensitively, as in VS Code.
  const map = (o: Record<string, string> = {}) =>
    Object.fromEntries(Object.entries(o).map(([k, v]) => [k.toLowerCase(), svg(v)]));
  const data = {
    file: svg(manifest.file),
    names: map(manifest.fileNames),
    exts: map(manifest.fileExtensions),
    lightNames: map(manifest.light?.fileNames),
    lightExts: map(manifest.light?.fileExtensions),
  };
  const used = new Set<string>([
    data.file,
    ...Object.values(data.names),
    ...Object.values(data.exts),
    ...Object.values(data.lightNames),
    ...Object.values(data.lightExts),
  ]);
  const read = (name: string) => fs.readFileSync(path.join(root, "icons", `${name}.svg`));
  return {
    name: "file-icons",
    resolveId: (id) => (id === "virtual:file-icons" ? "\0virtual:file-icons" : null),
    load: (id) => (id === "\0virtual:file-icons" ? `export default ${JSON.stringify(data)};` : null),
    configureServer(server) {
      server.middlewares.use("/file-icons/", (req, res, next) => {
        const name = decodeURIComponent((req.url ?? "").replace(/^\//, "").replace(/[?#].*$/, "").replace(/\.svg$/, ""));
        if (!used.has(name)) return next();
        res.setHeader("Content-Type", "image/svg+xml");
        res.setHeader("Cache-Control", "max-age=86400");
        res.end(read(name));
      });
    },
    generateBundle() {
      for (const name of used) this.emitFile({ type: "asset", fileName: `file-icons/${name}.svg`, source: read(name) });
      // The icons are MIT licensed; their notice ships with them.
      this.emitFile({ type: "asset", fileName: "file-icons/LICENSE", source: fs.readFileSync(path.join(root, "LICENSE")) });
    },
  };
}

/**
 * What pdf.js loads while it draws: character maps, the standard fonts, colour profiles and image decoders. Served from
 * /pdfjs/ in dev and emitted as assets in the build.
 */
function pdfFiles(): Plugin {
  const root = path.resolve("node_modules/pdfjs-dist");
  const folders = ["cmaps", "standard_fonts", "iccs", "wasm"];
  return {
    name: "pdf-files",
    configureServer(server) {
      server.middlewares.use("/pdfjs/", (req, res, next) => {
        const [folder, name] = decodeURIComponent((req.url ?? "").replace(/^\//, "").replace(/[?#].*$/, "")).split("/");
        const file = path.join(root, folder ?? "", path.basename(name ?? ""));
        if (!folders.includes(folder) || !name || !fs.existsSync(file)) return next();
        if (name.endsWith(".wasm")) res.setHeader("Content-Type", "application/wasm");
        if (name.endsWith(".js")) res.setHeader("Content-Type", "text/javascript");
        res.end(fs.readFileSync(file));
      });
    },
    generateBundle() {
      for (const folder of folders)
        for (const name of fs.readdirSync(path.join(root, folder)))
          this.emitFile({ type: "asset", fileName: `pdfjs/${folder}/${name}`, source: fs.readFileSync(path.join(root, folder, name)) });
      this.emitFile({ type: "asset", fileName: "pdfjs/LICENSE", source: fs.readFileSync(path.join(root, "LICENSE")) });
    },
  };
}

// https://vite.dev/config/
export default defineConfig(() => ({
  plugins: [vue(), tailwindcss(), fileIcons(), pdfFiles(), holdDuringGitOperations()],
  resolve: { alias: { "@": path.resolve("src") } },

  // Vite options tailored for Tauri development and only applied in `tauri dev` or `tauri build`
  //
  // 1. prevent Vite from obscuring rust errors
  clearScreen: false,
  // 2. tauri expects a fixed port, fail if that port is not available
  server: {
    port: 1420,
    strictPort: true,
    host: host || false,
    hmr: host
      ? {
          protocol: "ws",
          host,
          port: 1421,
        }
      : undefined,
    watch: {
      // 3. tell Vite to ignore watching `src-tauri`
      ignored: ["**/src-tauri/**"],
    },
  },
}));
