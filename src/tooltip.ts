// Tooltips for every `title` in the app, drawn by us instead of the system: the desktop app's
// native ones center each line and look nothing like the rest of the UI. While an element is
// hovered its title is moved aside (so the native tooltip stays away) and put back on leave.
// The first line reads as a heading, the rest is muted. Floating UI places it: below the element
// from the pointer on, above when there is no room below, and always inside the window.
import { computePosition, flip, offset, shift } from "@floating-ui/dom";

const DELAY = 500;
/** Moving from one tooltip to the next within this time shows the next at once. */
const WARM = 300;
const GAP = 6;
const MARGIN = 8;

const tip = document.createElement("div");
// Dark in both themes, left-aligned, the first line as heading.
tip.className =
  "app-tooltip fixed z-10000 max-w-[min(32rem,calc(100vw_-_1rem))] py-5 px-8 border border-[rgb(255_255_255/0.1)] rounded-[0.375rem] bg-[#24292f] text-[#f6f8fa] shadow-[0_0.25rem_0.75rem_rgb(0_0_0/0.3)] font-[family-name:var(--font)] text-[0.75rem]/[1.4] font-normal whitespace-pre-line [overflow-wrap:anywhere] pointer-events-none";
tip.setAttribute("role", "tooltip");
tip.hidden = true;

let target: HTMLElement | null = null;
let text = "";
let timer: ReturnType<typeof setTimeout> | undefined;
let lastHidden = 0;
let pointer = { x: 0, y: 0 };

/** Picks up a title that changes while its element is hovered. */
const observer = new MutationObserver(() => {
  if (!target) return;
  const t = target.getAttribute("title");
  if (t === null) return;
  text = t;
  target.removeAttribute("title");
  if (!tip.hidden) render();
});

function render() {
  const [head, ...rest] = text.split("\n");
  tip.replaceChildren();
  const h = document.createElement("div");
    h.textContent = head;
  tip.append(h);
  if (rest.length) {
    const r = document.createElement("div");
    r.className = "mt-2 text-[#b1bac4]";
    r.textContent = rest.join("\n");
    tip.append(r);
  }
  place();
}

/** Below the element, starting at the pointer; above it when there is no room below. */
function place() {
  if (!target) return;
  const el = target;
  const x = pointer.x - 12;
  // The element's own height, narrowed to where the pointer is, so the tip starts there.
  const anchor = {
    getBoundingClientRect: () => {
      const box = el.getBoundingClientRect();
      return { x, y: box.top, left: x, right: x, top: box.top, bottom: box.bottom, width: 0, height: box.height };
    },
  };
  void computePosition(anchor, tip, {
    strategy: "fixed",
    placement: "bottom-start",
    middleware: [offset(GAP), flip({ padding: MARGIN }), shift({ padding: MARGIN })],
  }).then(({ x: left, y: top }) => {
    if (target !== el) return;
    tip.style.left = `${left}px`;
    tip.style.top = `${top}px`;
  });
}

function show() {
  if (!target || !text.trim()) return;
  if (!tip.isConnected) document.body.append(tip);
  tip.hidden = false;
  render();
}

function release() {
  clearTimeout(timer);
  observer.disconnect();
  if (!tip.hidden) lastHidden = performance.now();
  tip.hidden = true;
  if (target && !target.hasAttribute("title")) target.setAttribute("title", text);
  target = null;
  text = "";
}

document.addEventListener("pointerover", (e) => {
  pointer = { x: e.clientX, y: e.clientY };
  const el = (e.target as Element | null)?.closest?.<HTMLElement>("[title]");
  if (el === target || (!el && target?.contains(e.target as Node))) return;
  release();
  if (!el) return;
  target = el;
  text = el.getAttribute("title") ?? "";
  el.removeAttribute("title");
  observer.observe(el, { attributes: true, attributeFilter: ["title"] });
  timer = setTimeout(show, performance.now() - lastHidden < WARM ? 0 : DELAY);
});

document.addEventListener("pointermove", (e) => {
  if (tip.hidden) pointer = { x: e.clientX, y: e.clientY };
});

document.addEventListener("pointerout", (e) => {
  if (target && !target.contains(e.relatedTarget as Node | null)) release();
});

for (const ev of ["pointerdown", "keydown", "wheel"] as const) document.addEventListener(ev, release, true);
document.addEventListener("scroll", release, true);
window.addEventListener("blur", release);
