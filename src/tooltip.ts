// Tooltips for every `title` in the app, drawn by us instead of the system: the desktop app's
// native ones center each line and look nothing like the rest of the UI. While an element is
// hovered its title is moved aside (so the native tooltip stays away) and put back on leave.
// The first line reads as a heading, the rest is muted.

const DELAY = 500;
/** Moving from one tooltip to the next within this time shows the next at once. */
const WARM = 300;
const GAP = 6;
const MARGIN = 8;

const tip = document.createElement("div");
tip.className = "app-tooltip";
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
  h.className = "app-tooltip-head";
  h.textContent = head;
  tip.append(h);
  if (rest.length) {
    const r = document.createElement("div");
    r.className = "app-tooltip-rest";
    r.textContent = rest.join("\n");
    tip.append(r);
  }
  place();
}

/** Below the element, starting at the pointer; above it when there is no room below. */
function place() {
  if (!target) return;
  const box = target.getBoundingClientRect();
  const w = tip.offsetWidth;
  const h = tip.offsetHeight;
  const x = Math.max(MARGIN, Math.min(pointer.x - 12, innerWidth - w - MARGIN));
  let y = box.bottom + GAP;
  if (y + h > innerHeight - MARGIN) y = Math.max(MARGIN, box.top - GAP - h);
  tip.style.left = `${x}px`;
  tip.style.top = `${y}px`;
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
