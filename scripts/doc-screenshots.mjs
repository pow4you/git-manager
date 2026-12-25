// Screenshots for docs/HOW-TO-USE.md, taken from the browser UI with the mock backend
// (src/dev/mock-ipc.ts), so they show demo data only. Numbered callouts are drawn into the page
// from the real element positions before each capture. The README has some of them without callouts.
//
// Usage: start the dev server (`pnpm dev`, port 1420), then `node scripts/doc-screenshots.mjs`.
// Uses the installed Microsoft Edge (or EDGE=<path to a Chromium browser>) through the DevTools
// protocol; nothing is downloaded.
import { spawn } from "node:child_process";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..");
const OUT = join(ROOT, "docs", "images");
const URL = process.env.DOC_URL ?? "http://localhost:1420/";
const EDGE = process.env.EDGE ?? "C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe";
const PORT = 9333;
const WIDTH = 1280;
const HEIGHT = 800;
/** The app's shortcuts use Command on a Mac. */
const MAC = process.platform === "darwin";
const only = process.argv.slice(2);

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

// ----- DevTools protocol -----

let ws;
let nextId = 1;
const pending = new Map();

async function connect() {
  for (let i = 0; i < 50; i++) {
    try {
      const list = await (await fetch(`http://127.0.0.1:${PORT}/json/list`)).json();
      const page = list.find((t) => t.type === "page");
      if (page) {
        ws = new WebSocket(page.webSocketDebuggerUrl);
        await new Promise((res, rej) => {
          ws.onopen = res;
          ws.onerror = rej;
        });
        ws.onmessage = (e) => {
          const msg = JSON.parse(e.data);
          const p = pending.get(msg.id);
          if (!p) return;
          pending.delete(msg.id);
          if (msg.error) p.reject(new Error(`${p.method}: ${msg.error.message}`));
          else p.resolve(msg.result);
        };
        return;
      }
    } catch {
      // not up yet
    }
    await sleep(200);
  }
  throw new Error("The browser did not start.");
}

function send(method, params = {}) {
  const id = nextId++;
  ws.send(JSON.stringify({ id, method, params }));
  return new Promise((resolve, reject) => pending.set(id, { resolve, reject, method }));
}

async function js(expression) {
  const r = await send("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true });
  if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description ?? r.exceptionDetails.text);
  return r.result.value;
}

// ----- Page helpers (injected after every load) -----

const HELPERS = String.raw`
window.__doc = {
  visible(el) {
    const r = el.getBoundingClientRect();
    return r.width > 0 && r.height > 0 && getComputedStyle(el).visibility !== "hidden";
  },
  // A spec is a CSS selector, or { text, in, sel, contains, nth, up }: the smallest visible element
  // matching sel (default: any) whose text is text (or contains it), inside "in"; "up" walks to a
  // parent matching that selector.
  find(spec) {
    if (typeof spec === "string") spec = { sel: spec };
    const scope = spec.in ? this.find(spec.in) : document;
    if (!scope) return null;
    let list = [...scope.querySelectorAll(spec.sel ?? "*")].filter((el) => this.visible(el));
    if (spec.text !== undefined) {
      const want = spec.text.toLowerCase();
      list = list.filter((el) => {
        const t = (el.innerText ?? el.value ?? "").trim().toLowerCase();
        return spec.contains ? t.includes(want) : t === want;
      });
      const area = (el) => { const r = el.getBoundingClientRect(); return r.width * r.height; };
      if (spec.nth === undefined) list.sort((a, b) => area(a) - area(b));
    }
    let el = list[spec.nth ?? 0] ?? null;
    if (el && spec.up) el = el.closest(spec.up);
    return el;
  },
  rect(spec) {
    const specs = Array.isArray(spec) ? spec : [spec];
    let box = null;
    for (const s of specs) {
      const el = this.find(s);
      if (!el) throw new Error("Not found: " + JSON.stringify(s));
      const r = el.getBoundingClientRect();
      box = box
        ? { left: Math.min(box.left, r.left), top: Math.min(box.top, r.top), right: Math.max(box.right, r.right), bottom: Math.max(box.bottom, r.bottom) }
        : { left: r.left, top: r.top, right: r.right, bottom: r.bottom };
    }
    return box;
  },
  // Numbered callouts: a box around each target and a badge at one of its corners.
  annotate(items) {
    const missing = items.filter((it) => [it.target].flat().some((x) => !this.find(x)));
    if (missing.length) throw new Error("Not found: " + missing.map((it) => it.n + " " + JSON.stringify(it.target)).join("; "));
    document.getElementById("__doc_overlay")?.remove();
    const layer = document.createElement("div");
    layer.id = "__doc_overlay";
    layer.style.cssText = "position:fixed;inset:0;pointer-events:none;z-index:2147483647";
    const color = "#e8590c";
    for (const it of items) {
      const r = this.rect(it.target);
      const pad = it.pad ?? 3;
      const box = document.createElement("div");
      box.style.cssText = "position:absolute;border:2.5px solid " + color + ";border-radius:7px;box-shadow:0 0 0 2px rgba(255,255,255,.85)";
      const L = Math.max(1, r.left - pad), T = Math.max(1, r.top - pad);
      const R = Math.min(innerWidth - 1, r.right + pad), B = Math.min(innerHeight - 1, r.bottom + pad);
      Object.assign(box.style, { left: L + "px", top: T + "px", width: R - L + "px", height: B - T + "px" });
      if (it.box !== false) layer.appendChild(box);
      const size = 24;
      const at = it.at ?? "tl";
      let x = at.includes("l") ? L - size / 2 : at.includes("r") ? R - size / 2 : (L + R) / 2 - size / 2;
      let y = at.includes("t") ? T - size / 2 : at.includes("b") ? B - size / 2 : (T + B) / 2 - size / 2;
      if (at === "left") { x = L - size - 6; y = (T + B) / 2 - size / 2; }
      if (at === "right") { x = R + 6; y = (T + B) / 2 - size / 2; }
      x = Math.min(Math.max(2, x), innerWidth - size - 2);
      y = Math.min(Math.max(2, y), innerHeight - size - 2);
      const badge = document.createElement("div");
      badge.textContent = String(it.n);
      badge.style.cssText =
        "position:absolute;width:" + size + "px;height:" + size + "px;border-radius:50%;background:" + color +
        ";color:#fff;font:700 13px/24px system-ui,sans-serif;text-align:center;box-shadow:0 0 0 2px #fff,0 1px 4px rgba(0,0,0,.35)";
      Object.assign(badge.style, { left: x + "px", top: y + "px" });
      layer.appendChild(badge);
    }
    document.body.appendChild(layer);
  },
};
`;

async function waitReady() {
  for (let i = 0; i < 100; i++) {
    await sleep(100);
    const ready = await js(`document.readyState === "complete" && !!document.querySelector("[data-surface=toolbar]")`).catch(() => false);
    if (ready) break;
  }
  await sleep(700);
}

/** A fresh start per scene: the app remembers the view, drafts and sizes in localStorage.
 * `query` picks mock data, e.g. `?release-files`. */
async function load(query = "") {
  await send("Page.navigate", { url: URL + query });
  await waitReady();
  await js("localStorage.clear()");
  await send("Page.reload", { ignoreCache: false });
  await waitReady();
  await js(HELPERS);
}

async function center(spec) {
  const r = await js(`(() => { const b = __doc.rect(${JSON.stringify(spec)}); return b; })()`);
  return { x: (r.left + r.right) / 2, y: (r.top + r.bottom) / 2 };
}

async function click(spec, { button = "left", wait = 350, double = false } = {}) {
  const { x, y } = await center(spec);
  await send("Input.dispatchMouseEvent", { type: "mouseMoved", x, y });
  for (const clickCount of double ? [1, 2] : [1]) {
    await send("Input.dispatchMouseEvent", { type: "mousePressed", x, y, button, clickCount });
    await send("Input.dispatchMouseEvent", { type: "mouseReleased", x, y, button, clickCount });
  }
  await sleep(wait);
}

async function type(spec, text) {
  await click(spec, { wait: 300 });
  await js(`(() => { const el = __doc.find(${JSON.stringify(spec)}); el.value = ${JSON.stringify(text)}; el.dispatchEvent(new Event("input", { bubbles: true })); })()`);
  await sleep(600);
}

/** A key on the focused element (or `spec`), as the app's handlers see it. */
async function key(name, { spec = null, ctrl = false, shift = false, times = 1, wait = 250 } = {}) {
  const target = spec ? `__doc.find(${JSON.stringify(spec)})` : "(document.activeElement ?? document.body)";
  for (let i = 0; i < times; i++)
    await js(`${target}.dispatchEvent(new KeyboardEvent("keydown", { key: ${JSON.stringify(name)}, ctrlKey: ${ctrl && !MAC}, metaKey: ${ctrl && MAC}, shiftKey: ${shift}, bubbles: true, cancelable: true }))`);
  await sleep(wait);
}

// Selects are ui/Select (Reka UI): open the list as a click would, then choose the option by its value.
async function choose(spec, value) {
  await js(`(async () => {
    const el = __doc.find(${JSON.stringify(spec)});
    el.dispatchEvent(new PointerEvent("pointerdown", { bubbles: true, button: 0, pointerType: "mouse" }));
    await new Promise((r) => setTimeout(r, 300));
    const item = document.querySelector(${JSON.stringify(`[role=option][data-value="${value}"]`)});
    item.focus();
    item.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
  })()`);
  await sleep(500);
}

/** Also in the README, without callouts, as `readme-<name>.png`. */
const README = ["overview", "changes", "review", "resplit", "branch-picker"];

async function capture(name) {
  const { data } = await send("Page.captureScreenshot", { format: "png" });
  writeFileSync(join(OUT, `${name}.png`), Buffer.from(data, "base64"));
  console.log(`docs/images/${name}.png`);
}

async function shoot(name, items) {
  // Park the pointer in a corner so no hover state shows.
  await send("Input.dispatchMouseEvent", { type: "mouseMoved", x: WIDTH - 2, y: HEIGHT - 2 });
  await sleep(200);
  if (README.includes(name)) await capture(`readme-${name}`);
  await js(`__doc.annotate(${JSON.stringify(items)})`);
  await sleep(150);
  await capture(name);
  await js(`document.getElementById("__doc_overlay")?.remove()`);
}

// ----- Scenes -----

const tab = (label) => ({ sel: "[data-surface=sidebar] nav button", text: label, contains: true });
const btn = (label, extra = {}) => ({ sel: "button", text: label, ...extra });
const sidebarRow = (name) => ({ sel: "[data-surface=sidebar] .branch .name", text: name, up: ".branch" });
const releaseRow = (name) => ({ sel: "[data-surface=sidebar] .release .name", text: name, up: ".release" });
const menuItem = (label) => ({ sel: "[role=menuitem], .menu button, .menu li", text: label, contains: true });

const bar = (title) => ({ sel: "[data-surface=sidebar] .section-bar", text: title, contains: true });
const isOpen = (title) => js(`!!__doc.find(${JSON.stringify(bar(title))}).closest(".sidebar-section.open")`);

/** Folds these sidebar sections, to make room for the others. */
async function foldSections(...titles) {
  for (const title of titles) if (await isOpen(title)) await click(bar(title), { wait: 600 });
}

/** The Releases section opened, with room made by folding the sections above it, and the draft
 * v0.4.0 and v0.3.0 folded open to their files. */
async function releasesOpen() {
  await foldSections("Local", "Remote", "Worktrees", "Stashes", "Pull requests", "Pipelines");
  if (!(await isOpen("Releases"))) await click(bar("Releases"), { wait: 900 });
  await click({ sel: "[data-surface=sidebar] .release .toggle", nth: 0 }, { wait: 300 });
  await click({ sel: "[data-surface=sidebar] .release .toggle", nth: 1 }, { wait: 300 });
}

/** Scenes that need other mock data than the plain demo repository. */
const queries = {
  releases: "?release-files",
  "attach-files": "?release-files",
  "publish-release": "?release-files",
};

const scenes = {
  async overview() {
    await click(tab("History"));
    await click({ sel: ".graph .row .text", text: "Underline tweak" });
    await shoot("overview", [
      { n: 1, target: btn("Repository", { contains: true }), at: "tr" },
      { n: 2, target: "[data-surface=sidebar] nav", at: "tl" },
      { n: 3, target: [sidebarRow("main"), sidebarRow("sliding-underline")], at: "r" },
      { n: 4, target: [{ sel: "[data-surface=sidebar] .branch .pr", nth: 0 }, { sel: "[data-surface=sidebar] .branch .status-dot", nth: 1 }], at: "br", pad: 4 },
      { n: 5, target: ".graph .row.worktree", at: "l" },
      { n: 6, target: ".graph .row.selected", at: "l" },
      { n: 7, target: "section.detail", at: "bl" },
      { n: 8, target: [btn("Sync"), btn("Open")], at: "bl" },
      { n: 9, target: "[data-surface=toolbar] [title=Settings]", at: "bl" },
    ]);
  },

  async graph() {
    await click(tab("History"));
    await click({ sel: ".graph .row button.merge-fold", nth: 1 }, { wait: 700 });
    await click({ sel: ".graph .row .text", text: "Underline tweak" });
    await shoot("graph", [
      { n: 1, target: { sel: ".graph .bubble.head" }, at: "tl" },
      { n: 2, target: { sel: ".graph .bubble-wrap .host", nth: 0 }, at: "l" },
      { n: 3, target: { sel: ".graph .bubble.remote", nth: 0 }, at: "bl" },
      { n: 4, target: { sel: ".graph .row.stash", nth: 0 }, at: "l" },
      { n: 5, target: { sel: ".graph button.merge-fold.folded" }, at: "l" },
      { n: 6, target: { sel: ".graph .body-mark", nth: 0 }, at: "r", pad: 3 },
      { n: 7, target: { sel: ".graph .row.worktree", nth: 1 }, at: "right", pad: 0 },
      { n: 8, target: [{ sel: ".graph-box .header .col.author" }, { sel: ".graph-box .header .col.date" }], at: "tr" },
    ]);
  },

  async changes() {
    await click(tab("Changes"), { wait: 600 });
    await click({ sel: ".changes li.file .name", text: "search.ts" }, { wait: 700 });
    await click({ sel: ".changes li.file .name", text: "helper.ts", up: "li" }, { wait: 300 });
    await click({ sel: ".changes li.file .name", text: "search.ts" }, { wait: 700 });
    await shoot("changes", [
      { n: 1, target: { sel: ".changes ul.tree" }, at: "tl", pad: 2 },
      { n: 2, target: { sel: "button.split" }, at: "tr" },
      { n: 3, target: { sel: ".diff .hunk-head", nth: 0 }, at: "tl" },
      { n: 4, target: { sel: ".diff .gutter", nth: 1 }, at: "left", pad: 2 },
      { n: 5, target: [{ sel: "input.summary" }, { sel: "button.suggest" }], at: "tl" },
      { n: 6, target: [{ sel: ".commit-row button:is(.primary,[data-variant=primary])" }, btn("Later")], at: "bl" },
    ]);
  },

  async review() {
    await click(tab("Changes"), { wait: 1200 });
    await click({ sel: "button.split" }, { wait: 900 });
    await shoot("review", [
      { n: 1, target: { sel: ".dialog section.column.out" }, at: "tl" },
      { n: 2, target: { sel: ".dialog .lane-head", nth: 1 }, at: "tl" },
      { n: 3, target: { sel: ".dialog .lane section.column article.card", nth: 0 }, at: "l" },
      { n: 4, target: { sel: ".dialog .lane section.column .reason", nth: 0 }, at: "right", pad: 2 },
      { n: 5, target: { sel: ".dialog .lane .col-head [role=combobox]", nth: 1 }, at: "right" },
      { n: 6, target: { sel: ".dialog button:is(.primary,[data-variant=primary])" }, at: "tl" },
    ]);
  },

  async "commit-menu"() {
    await click(tab("History"));
    await click({ sel: ".graph .row .text", text: "Underline tweak" }, { button: "right", wait: 500 });
    await shoot("commit-menu", [
      { n: 1, target: { sel: "[role=menu], .menu", nth: 0 }, at: "tr", pad: 2 },
      { n: 2, target: menuItem("Check out"), at: "left" },
      { n: 3, target: menuItem("New from here"), at: "left" },
      { n: 4, target: menuItem("Edit"), at: "left" },
      { n: 5, target: menuItem("To another branch"), at: "left" },
      { n: 6, target: { sel: ".context-menu .chips", nth: 1 }, at: "right" },
      { n: 7, target: { sel: "[role=menuitem]", text: "Copy" }, at: "left" },
      { n: 8, target: menuItem("Look into it"), at: "left" },
    ]);
  },

  async "branch-menu"() {
    await click(sidebarRow("mixed"), { button: "right", wait: 500 });
    await shoot("branch-menu", [
      { n: 1, target: menuItem("Switch to"), at: "left" },
      { n: 2, target: menuItem("Push to origin"), at: "left" },
      { n: 3, target: menuItem("Merge"), at: "left" },
      { n: 4, target: menuItem("Commits"), at: "left" },
      { n: 5, target: menuItem("Delete"), at: "left" },
    ]);
  },

  async resplit() {
    // The "2 changes" badge opens it sorted, so there are branches to point at.
    await click({ sel: "[data-surface=sidebar] button.groups" }, { wait: 1200 });
    await shoot("resplit", [
      { n: 1, target: { sel: ".dialog p [role=combobox]", nth: 0 }, at: "bl" },
      { n: 2, target: { sel: ".dialog section.column.out" }, at: "tl" },
      { n: 3, target: { sel: ".dialog input.name", nth: 0 }, at: "tl" },
      { n: 4, target: { sel: ".dialog .status", nth: 0 }, at: "left", pad: 2 },
      { n: 5, target: ".dialog .side", at: "tr" },
      { n: 6, target: [{ sel: ".dialog label.delete", nth: 0 }, { sel: ".dialog label.delete", nth: 1 }], at: "tl" },
      { n: 7, target: { sel: ".dialog button:is(.primary,[data-variant=primary])" }, at: "tr" },
    ]);
  },

  async "layout-settings"() {
    await click("[data-surface=toolbar] [title=Settings]");
    await click({ sel: ".settings nav button", text: "Branches" });
    await choose({ sel: ".settings [role=combobox]", nth: 1 }, "timeboxed");
    await shoot("layout-settings", [
      { n: 1, target: { sel: ".settings section [role=combobox]", nth: 0 }, at: "tl" },
      { n: 2, target: { sel: ".settings input.font-mono", nth: 0 }, at: "tl" },
      { n: 3, target: ".settings .examples", at: "tl" },
      { n: 4, target: { sel: ".settings section [role=combobox]", nth: 1 }, at: "tl" },
      { n: 5, target: { sel: ".settings section [role=combobox]", nth: 3 }, at: "tl" },
      { n: 6, target: { sel: ".settings .font-mono", text: "main, day/", contains: true }, at: "left" },
    ]);
  },

  async "layout-at-work"() {
    await click("[data-surface=toolbar] [title=Settings]");
    await click({ sel: ".settings nav button", text: "Branches" });
    await choose({ sel: ".settings [role=combobox]", nth: 1 }, "timeboxed");
    await click("[data-surface=toolbar] [title=Settings]");
    await click(btn("Sync"), { wait: 800 });
    await foldSections("Remote", "Worktrees", "Stashes", "Pull requests", "Pipelines");
    await click(tab("Changes"));
    await type({ sel: "input.summary" }, "Fix the footer on small screens");
    await sleep(500);
    await shoot("layout-at-work", [
      { n: 1, target: ".stray-bar", at: "tl", pad: 0 },
      { n: 2, target: { sel: "[data-surface=sidebar] .lock", nth: 0 }, at: "left", pad: 4 },
      { n: 3, target: btn("Start today's branch", { contains: true }), at: "right" },
      { n: 4, target: btn("Close"), at: "right" },
      { n: 5, target: { sel: "[data-surface=sidebar] button.groups" }, at: "right" },
      { n: 6, target: { sel: ".commit-row button:is(.primary,[data-variant=primary])" }, at: "tl" },
    ]);
  },

  async "branch-picker"() {
    await click(tab("History"));
    await key("b", { ctrl: true, wait: 500 });
    // Past the five actions to the first branch, so its › shows.
    await key("ArrowDown", { times: 5 });
    await shoot("branch-picker", [
      { n: 1, target: ".menu input", at: "tl" },
      { n: 2, target: [{ sel: "[role=option]", text: "Sync", contains: true }, { sel: "[role=option]", text: "New branch", contains: true }], at: "right" },
      { n: 3, target: { sel: "[role=button]", text: "Recent", contains: true }, at: "right" },
      { n: 4, target: { sel: "[role=option] .star[aria-pressed=true]", nth: 0 }, at: "left", pad: 3 },
      { n: 5, target: [{ sel: "[role=option] .count", nth: 0 }, { sel: "[role=option] .upstream", nth: 0 }], at: "bl" },
      { n: 6, target: "[aria-selected=true] .arrow", at: "right", pad: 3 },
      { n: 7, target: ".menu .gear", at: "tr", pad: 2 },
    ]);
  },

  async search() {
    await click(tab("History"));
    await key("p", { ctrl: true, wait: 500 });
    await type(".palette input", "search");
    await sleep(500);
    await shoot("search", [
      { n: 1, target: ".palette input", at: "tl" },
      { n: 2, target: { sel: ".palette section", nth: 1 }, at: "left" },
      { n: 3, target: { sel: ".palette [role=option] .hit", nth: 0 }, at: "tr", pad: 3 },
      { n: 4, target: { sel: ".palette section", nth: 3 }, at: "left" },
      { n: 5, target: { sel: ".palette [role=option] .detail", nth: 3 }, at: "tr", pad: 3 },
      { n: 6, target: { sel: ".palette section", nth: 4 }, at: "left" },
    ]);
  },

  async "graph-search"() {
    await click(tab("History"));
    await key("f", { ctrl: true, wait: 400 });
    await type(".bar[role=search] input", "upgrade");
    await sleep(400);
    await key("Enter", { spec: ".bar[role=search] input", wait: 400 });
    await shoot("graph-search", [
      { n: 1, target: ".bar[role=search] input", at: "tl" },
      { n: 2, target: ".bar[role=search] .count", at: "bl", pad: 1 },
      { n: 3, target: [{ sel: ".bar[role=search] .icon-button", nth: 1 }, { sel: ".bar[role=search] .icon-button", nth: 2 }], at: "b", pad: 1 },
      { n: 4, target: ".bar[role=search] .diffs", at: "br", pad: 2 },
      { n: 5, target: ".graph .row.selected", at: "l" },
      { n: 6, target: { sel: ".graph .row.unmatched", nth: 6 }, at: "l" },
    ]);
  },

  async releases() {
    await releasesOpen();
    await shoot("releases", [
      { n: 1, target: { sel: "[data-surface=sidebar] .release span", text: "draft" }, at: "left", pad: 2 },
      { n: 2, target: [{ sel: "[data-surface=sidebar] .release .status-dot", nth: 1 }, { sel: "[data-surface=sidebar] .release .when", nth: 1 }], at: "right", pad: 3 },
      { n: 3, target: [{ sel: "[data-surface=sidebar] .release-file", nth: 0 }, { sel: "[data-surface=sidebar] .release-file", nth: 2 }], at: "r" },
      { n: 4, target: { sel: "[data-surface=sidebar] .release .toggle", nth: 1 }, at: "l", pad: 2 },
    ]);
  },

  async "attach-files"() {
    await releasesOpen();
    await click(releaseRow("v0.4.0"), { button: "right", wait: 500 });
    await click(menuItem("Attach files"), { wait: 800 });
    await click({ sel: ".dialog .files-field button:is(.link,[data-variant=link])" }, { wait: 900 });
    await click({ sel: ".dialog .files-field label.check input" }, { wait: 400 });
    await shoot("attach-files", [
      { n: 1, target: ".dialog .files-field .list", at: "tl" },
      { n: 2, target: ".dialog .files-field .older", at: "b", pad: 2 },
      { n: 3, target: ".dialog .files-field label.check", at: "left" },
      { n: 4, target: ".dialog .files-field .warning", at: "left" },
      { n: 5, target: ".dialog button:is(.primary,[data-variant=primary])", at: "tr" },
    ]);
  },

  async "publish-release"() {
    await releasesOpen();
    await click(releaseRow("v0.4.0"), { button: "right", wait: 500 });
    await click(menuItem("Publish"), { wait: 800 });
    await shoot("publish-release", [
      { n: 1, target: ".dialog .lines", at: "left" },
      { n: 2, target: ".dialog .warning", at: "left" },
    ]);
  },

  async "drip-feed"() {
    await click(sidebarRow("main"), { button: "right", wait: 500 });
    await click({ sel: ".context-menu .chips button", text: "One by one", contains: true }, { wait: 900 });
    await shoot("drip-feed", [
      { n: 1, target: { sel: ".dialog input", nth: 0 }, at: "tr" },
      { n: 2, target: [{ sel: ".dialog label", text: "Every", contains: true }, { sel: ".dialog label", text: "Once a day", contains: true }], at: "left" },
      { n: 3, target: ".dialog table", at: "tl" },
      { n: 4, target: ".dialog button:is(.primary,[data-variant=primary])", at: "tr" },
    ]);
  },
};

// ----- Run -----

mkdirSync(OUT, { recursive: true });
const profile = mkdtempSync(join(tmpdir(), "doc-shots-"));
const browser = spawn(
  EDGE,
  [
    "--headless=new",
    `--remote-debugging-port=${PORT}`,
    `--user-data-dir=${profile}`,
    "--lang=en-US",
    "--hide-scrollbars",
    "--no-first-run",
    "--no-default-browser-check",
    `--window-size=${WIDTH},${HEIGHT}`,
    "about:blank",
  ],
  { stdio: "ignore" },
);

let failed = false;
try {
  await connect();
  await send("Page.enable");
  await send("Runtime.enable");
  await send("Emulation.setDeviceMetricsOverride", { width: WIDTH, height: HEIGHT, deviceScaleFactor: 2, mobile: false });
  await send("Emulation.setEmulatedMedia", {
    features: [
      { name: "prefers-color-scheme", value: "light" },
      { name: "prefers-reduced-motion", value: "reduce" },
    ],
  });
  await send("Emulation.setLocaleOverride", { locale: "en-US" }).catch(() => {});
  await send("Emulation.setTimezoneOverride", { timezoneId: "Europe/Vienna" }).catch(() => {});
  for (const [name, run] of Object.entries(scenes)) {
    if (only.length && !only.includes(name)) continue;
    try {
      await load(queries[name]);
      await run();
    } catch (e) {
      failed = true;
      console.error(`${name}: ${e.message}`);
    }
  }
} finally {
  await send("Browser.close").catch(() => {});
  browser.kill();
  // Edge's helper processes let go of the profile a moment later.
  for (let i = 0; i < 20; i++) {
    try {
      rmSync(profile, { recursive: true, force: true });
      break;
    } catch {
      await sleep(250);
    }
  }
}
process.exit(failed ? 1 : 0);
