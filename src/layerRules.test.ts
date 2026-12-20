import { describe, expect, it } from "vitest";

/**
 * The MVVM layers (Rework: frontend MVVM in PLAN.md), checked over every source file:
 *
 *   View (.vue) → View-model (viewmodels/) → Stores (stores/)
 *                       ↓
 *                 Gateway (gateway/) ══ IPC ══ Rust backend
 *
 * Each rule counts the files that still break it. A count may only go down. When a group moves
 * and you lower one, lower its number here too, so it cannot creep back up; the test says which
 * and names the files left. The rework is done when every count is 0.
 *
 * Type imports are always fine: a view may name `TagRow` or `Branch`. The rules are about values.
 *
 * Views, dialog state and menus may read the UI stores (`UI_STORES`): state no backend group owns,
 * which any view-model may write too (src/viewmodels/README.md). Every other store goes through
 * the view-model that writes it.
 */
const LEFT = {
  /** Only the gateway talks to Tauri (`invoke`, `listen`, the plugins). */
  tauriOutsideGateway: 0,
  /** Only view-models call the gateway (`api.ts` re-exports it until the last group moves). */
  gatewayOutsideViewModels: 0,
  /** Nothing takes a value from `@/api`: commands come from a view-model, helpers from `@/format`. */
  apiValues: 0,
  /** Views read view-models and the UI stores, never a group's store. */
  viewsReadingStores: 0,
  /** Dialog state (`components/**.ts`) and menus read view-models and the UI stores, never a group's store. */
  screensReadingStores: 0,
  /** Stores are plain state: no view-model, no gateway, no `@/api`. */
  storesDoingIO: 0,
  /** A view-model calls only its own group's gateway file (and `platform`), and never imports a `.vue` file. */
  viewModelsCrossing: 0,
};

/** Stores of the UI itself (open dialogs, menus, the view, notices, the sidebar's layout). */
const UI_STORES = ["dialogs", "menu", "ui", "notices", "sidebar", "sidebarSections"].map((s) => `stores/${s}`);

const sources = import.meta.glob<string>(["./**/*.vue", "./**/*.ts", "!./**/*.test.ts", "!./dev/**"], {
  query: "?raw",
  import: "default",
  eager: true,
});

interface Import {
  /** `stores/tags`, `gateway/tags`, `api`, `@tauri-apps/api/core`, `vue`. */
  target: string;
  /** Only types come in (`import type`, or every name marked `type`). */
  typeOnly: boolean;
  /** The value names it brings in (`useTagsStore`, `filterList`), for static imports. */
  names?: string[];
}

/** `./x` or `../x` against the file's folder, `@/x` from src; packages as they are. */
function resolve(file: string, spec: string): string {
  let path: string;
  if (spec.startsWith("@/")) path = spec.slice(2);
  else if (spec.startsWith(".")) {
    const parts = file.slice(2).split("/").slice(0, -1);
    for (const p of spec.split("/")) {
      if (p === "..") parts.pop();
      else if (p !== ".") parts.push(p);
    }
    path = parts.join("/");
  } else return spec;
  return path.replace(/\.(ts|vue)$/, "").replace(/\/index$/, "");
}

/** The imports of a file: static ones, re-exports and dynamic `import("...")`. */
function importsOf(file: string, text: string): Import[] {
  const out: Import[] = [];
  for (const m of text.matchAll(/^\s*(import|export)\s+(type\s+)?([^;]*?)\s+from\s+["']([^"']+)["']/gm)) {
    const names = m[3].match(/\{([^}]*)\}/)?.[1];
    const defaultName = m[3].split("{")[0].replace(",", "").trim();
    const allTyped = !!names && !defaultName && names.split(",").map((n) => n.trim()).filter(Boolean).every((n) => n.startsWith("type "));
    const valueNames = [
      ...(defaultName ? [defaultName] : []),
      ...(names ?? "").split(",").map((n) => n.trim()).filter((n) => n && !n.startsWith("type ")).map((n) => n.split(/\s+as\s+/).pop()!),
    ];
    out.push({ target: resolve(file, m[4]), typeOnly: !!m[2] || allTyped, names: m[2] ? [] : valueNames });
  }
  for (const m of text.matchAll(/^\s*import\s+["']([^"']+)["']/gm)) out.push({ target: resolve(file, m[1]), typeOnly: false });
  for (const m of text.matchAll(/\bimport\(\s*["']([^"']+)["']\s*\)/g)) out.push({ target: resolve(file, m[1]), typeOnly: false });
  return out;
}

const files = Object.entries(sources).map(([file, text]) => {
  const path = file.slice(2);
  return {
    path,
    imports: importsOf(file, text),
    view: path.endsWith(".vue"),
    store: path.startsWith("stores/"),
    viewModel: path.startsWith("viewmodels/"),
    gateway: path.startsWith("gateway/"),
    screen: (path.startsWith("components/") && path.endsWith(".ts")) || path.startsWith("menus/"),
  };
});
type File = (typeof files)[number];

const values = (f: File) => f.imports.filter((i) => !i.typeOnly);
const isStore = (t: string) => t.startsWith("stores/");
const isGateway = (t: string) => t.startsWith("gateway/");
const isTauri = (t: string) => t.startsWith("@tauri-apps/");
const isApi = (t: string) => t === "api";
const isViewModel = (t: string) => t.startsWith("viewmodels/");
/**
 * A group's store hook that the file imports and uses. A store file's helper functions
 * (`filterList`, `fuzzyFind`) are not its state, and the UI stores may be read.
 */
const storeHooks = (f: File, text: string) => {
  const body = text.replace(/import[^;]*;/g, "");
  return values(f).some(
    (i) =>
      isStore(i.target) &&
      !UI_STORES.includes(i.target) &&
      (i.names ?? []).some((n) => /^use\w+Store$/.test(n) && new RegExp(`\\b${n}\\b`).test(body)),
  );
};

const textOf = Object.fromEntries(Object.entries(sources).map(([file, text]) => [file.slice(2), text]));

const breaking: Record<keyof typeof LEFT, (f: File) => boolean> = {
  tauriOutsideGateway: (f) => !f.gateway && f.imports.some((i) => isTauri(i.target)),
  gatewayOutsideViewModels: (f) => !f.viewModel && f.path !== "api.ts" && values(f).some((i) => isGateway(i.target)),
  apiValues: (f) => values(f).some((i) => isApi(i.target)),
  viewsReadingStores: (f) => f.view && storeHooks(f, textOf[f.path]),
  screensReadingStores: (f) => f.screen && storeHooks(f, textOf[f.path]),
  storesDoingIO: (f) => f.store && values(f).some((i) => isViewModel(i.target) || isGateway(i.target) || isApi(i.target)),
  viewModelsCrossing: (f) => {
    if (!f.viewModel) return false;
    const own = `gateway/${f.path.slice("viewmodels/".length).replace(/\.ts$/, "")}`;
    return f.imports.some((i) => i.target.endsWith(".vue") || (!i.typeOnly && isGateway(i.target) && i.target !== own && i.target !== "gateway/platform"));
  },
};

describe("layers", () => {
  for (const key of Object.keys(LEFT) as (keyof typeof LEFT)[]) {
    it(`${key}: ${LEFT[key]} left`, () => {
      const left = files.filter(breaking[key]).map((f) => f.path).sort();
      const list = left.map((p) => `\n  ${p}`).join("");
      expect(left.length, `${key} went up to ${left.length}: move the call behind a view-model (src/viewmodels/README.md)${list}`).toBeLessThanOrEqual(LEFT[key]);
      expect(left.length, `${key} went down to ${left.length}: set LEFT.${key} in src/layerRules.test.ts to ${left.length}${list}`).toBe(LEFT[key]);
    });
  }

  it("finds the source files", () => {
    expect(files.length).toBeGreaterThan(300);
    expect(files.some((f) => f.gateway)).toBe(true);
    expect(files.some((f) => f.viewModel)).toBe(true);
  });

  it("reads type imports as types", () => {
    const parse = (line: string) => importsOf("./x.ts", line)[0];
    expect(parse('import type { A } from "@/api";').typeOnly).toBe(true);
    expect(parse('import { type A, type B } from "@/api";').typeOnly).toBe(true);
    expect(parse('import { type A, b } from "@/api";').typeOnly).toBe(false);
    expect(parse('import { api } from "./api";')).toEqual({ target: "api", typeOnly: false, names: ["api"] });
    expect(parse('import X from "../stores/tags";').target).toBe("stores/tags");
    expect(parse('import { useTagsStore, type T, filterList as f } from "@/stores/tags";').names).toEqual(["useTagsStore", "f"]);
  });
});
