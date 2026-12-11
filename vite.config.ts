import { defineConfig } from "vite";
import type { Plugin } from "vite";
import vue from "@vitejs/plugin-vue";
// @ts-expect-error type error without @types/node package
import process from "node:process";
// @ts-expect-error type error without @types/node package
import fs from "node:fs";
// @ts-expect-error type error without @types/node package
import path from "node:path";
const host = process.env.TAURI_DEV_HOST;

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

// https://vite.dev/config/
export default defineConfig(() => ({
  plugins: [vue(), fileIcons()],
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
