// Tooltips for every `title` in the app, drawn by us instead of the system: the desktop app's
// native ones center each line and look nothing like the rest of the UI. While an element is
// hovered its title, and those of the elements around it, are moved aside (so the native tooltip
// stays away: it would show the title of the row around an icon) and put back on leave.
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
  "app-tooltip fixed z-10000 max-w-[min(32rem,calc(100vw_-_1rem))] py-5 px-8 border border-[rgb(255_255_255/0.1)] rounded-[0.375rem] bg-[#24292f] text-[#f6f8fa] shadow-[0_0.25rem_0.75rem_rgb(0_0_0/0.3)] font-[family-name:var(--font)] text-12/[1.4] font-normal whitespace-pre-line [overflow-wrap:anywhere] pointer-events-none";
tip.setAttribute("role", "tooltip");
tip.hidden = true;

let target: HTMLElement | null = null;
let text = "";
/** The titles moved aside, of the element and of those around it, put back on leave. */
const aside = new Map<HTMLElement, string>();
let timer: ReturnType<typeof setTimeout> | undefined;
let lastHidden = 0;
let pointer = { x: 0, y: 0 };

/** Moves the titles of the element and of everything around it aside. */
function moveAside(from: HTMLElement) {
  for (let el: HTMLElement | null = from; el; el = el.parentElement) {
    const title = el.getAttribute("title");
    if (title === null) continue;
    aside.set(el, title);
    el.removeAttribute("title");
  }
}

/** Picks up a title that changes while its element is hovered. */
const observer = new MutationObserver((changes) => {
  if (!target || !changes.some((c) => (c.target as HTMLElement).hasAttribute("title"))) return;
  moveAside(target);
  const now = aside.get(target) ?? "";
  if (now === text) return;
  text = now;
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

/** What a button says, when some of it is cut off ("…") and its title does not say it. */
function cutWords(el: HTMLElement) {
  const words = [...el.querySelectorAll<HTMLElement>("[data-words]")].find((w) => w.scrollWidth > w.clientWidth)?.innerText;
  return words && !text.includes(words) ? words : "";
}

function show() {
  if (!target) return;
  const words = cutWords(target);
  if (words) text = text ? `${words}\n${text}` : words;
  if (!text.trim()) return;
  if (!tip.isConnected) document.body.append(tip);
  tip.hidden = false;
  render();
}

function release() {
  clearTimeout(timer);
  observer.disconnect();
  if (!tip.hidden) lastHidden = performance.now();
  tip.hidden = true;
  for (const [el, title] of aside) if (!el.hasAttribute("title")) el.setAttribute("title", title);
  aside.clear();
  target = null;
  text = "";
}

document.addEventListener("pointerover", (e) => {
  pointer = { x: e.clientX, y: e.clientY };
  const el = (e.target as Element | null)?.closest?.<HTMLElement>("[title], [data-button]");
  if (el === target || (!el && target?.contains(e.target as Node))) return;
  release();
  if (!el) return;
  target = el;
  moveAside(el);
  text = aside.get(el) ?? "";
  for (let a: HTMLElement | null = el; a; a = a.parentElement) observer.observe(a, { attributes: true, attributeFilter: ["title"] });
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
