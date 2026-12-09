// Drag and drop inside the window, built on pointer events. HTML5 drag and drop is not used:
// on Windows it stops working while the webview takes file drops from Explorer, which adding
// folders as repositories needs.
//
// A drag source calls `startDrag` from its pointerdown handler. A drop target is any element
// with `data-accept` (space-separated tags it takes) and optionally `data-drop-id` (it does not
// take a payload with the same id, so nothing drops onto itself) and `data-hint-<tag>` (what
// dropping a payload with that first tag would do, shown next to the pointer). On drop the target receives a `gm-drop` DOM event with a `DropDetail`;
// Vue templates listen with `@gm-drop`.
import { reactive } from "vue";

export interface DragPayload {
  /** What it is, matched against targets' `data-accept`: "branch", "commit", "chain". */
  tags: string[];
  /** Branch name (`feature` or `origin/feature`) or commit hash. */
  id: string;
  /** Shown next to the pointer. */
  label: string;
}

export interface DropDetail {
  payload: DragPayload;
  x: number;
  y: number;
}

export const drag = reactive({
  payload: null as DragPayload | null,
  x: 0,
  y: 0,
  /** Hint of the target under the pointer, or null when there is none. */
  hint: null as string | null,
});

const THRESHOLD = 5;
const EDGE = 32;

function accepts(el: Element, p: DragPayload): boolean {
  const tags = (el.getAttribute("data-accept") ?? "").split(/\s+/);
  if (!p.tags.some((t) => tags.includes(t))) return false;
  return el.getAttribute("data-drop-id") !== p.id;
}

/** Innermost element under the point that takes the payload. */
function targetAt(x: number, y: number, p: DragPayload): HTMLElement | null {
  let el = document.elementFromPoint(x, y);
  while (el) {
    const t = el.closest("[data-accept]");
    if (!t) return null;
    if (accepts(t, p)) return t as HTMLElement;
    el = t.parentElement;
  }
  return null;
}

/** Scroll a scrollable area while the pointer is near its top or bottom edge. */
function autoScroll(x: number, y: number) {
  let el = document.elementFromPoint(x, y) as HTMLElement | null;
  while (el && !(el.scrollHeight > el.clientHeight && getComputedStyle(el).overflowY !== "visible")) el = el.parentElement;
  if (!el) return;
  const r = el.getBoundingClientRect();
  if (y < r.top + EDGE) el.scrollTop -= 12;
  else if (y > r.bottom - EDGE) el.scrollTop += 12;
}

export function startDrag(e: PointerEvent, payload: DragPayload) {
  if (e.button !== 0 || drag.payload) return;
  // Pressing a control inside a draggable row uses the control.
  if ((e.target as Element | null)?.closest("input, select, textarea, button, a, [contenteditable]")) return;
  const sx = e.clientX;
  const sy = e.clientY;
  let started = false;
  let over: HTMLElement | null = null;
  let timer = 0;
  let last = { x: sx, y: sy };

  const setOver = (t: HTMLElement | null) => {
    if (t === over) return;
    over?.classList.remove("drop-over");
    t?.classList.add("drop-over");
    over = t;
    drag.hint = t ? (t.getAttribute(`data-hint-${payload.tags[0]}`) ?? "") : null;
  };
  const update = () => {
    drag.x = last.x;
    drag.y = last.y;
    setOver(targetAt(last.x, last.y, payload));
  };
  const move = (ev: PointerEvent) => {
    last = { x: ev.clientX, y: ev.clientY };
    if (!started) {
      if (Math.hypot(ev.clientX - sx, ev.clientY - sy) < THRESHOLD) return;
      started = true;
      drag.payload = payload;
      document.body.classList.add("dragging");
      window.getSelection()?.removeAllRanges();
      // Keep scrolling near the edges even when the pointer stops moving.
      timer = window.setInterval(() => {
        autoScroll(last.x, last.y);
        update();
      }, 40);
    }
    update();
  };
  const stop = () => {
    window.removeEventListener("pointermove", move);
    window.removeEventListener("pointerup", up);
    window.removeEventListener("keydown", key, true);
    window.clearInterval(timer);
    document.body.classList.remove("dragging");
    setOver(null);
    drag.payload = null;
    drag.hint = null;
  };
  const up = (ev: PointerEvent) => {
    const target = over;
    stop();
    if (!started) return;
    // The click that follows a drag is not a click on the row it ended on.
    const swallow = (c: Event) => {
      c.stopPropagation();
      c.preventDefault();
    };
    window.addEventListener("click", swallow, { capture: true, once: true });
    setTimeout(() => window.removeEventListener("click", swallow, true), 0);
    target?.dispatchEvent(
      new CustomEvent<DropDetail>("gm-drop", { detail: { payload, x: ev.clientX, y: ev.clientY } }),
    );
  };
  // Escape cancels the drag and closes nothing else.
  const key = (ev: KeyboardEvent) => {
    if (ev.key !== "Escape" || !started) return;
    ev.stopImmediatePropagation();
    ev.preventDefault();
    stop();
  };
  window.addEventListener("pointermove", move);
  window.addEventListener("pointerup", up);
  window.addEventListener("keydown", key, true);
}
