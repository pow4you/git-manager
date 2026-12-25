// How a dialog moves on its own: away when it closes, taller or shorter when its content does, and
// a shake when something is wrong.
// With reduced motion both happen at once.
import type { Ref } from "vue";
import { onBeforeUnmount, onMounted } from "vue";
import { knock } from "./chime";

export const LEAVE_MS = 111;
/** Growing: quick at first, then settling. */
export const OPEN = { duration: 333, easing: "cubic-bezier(0.22, 1, 0.36, 1)" };

export const still = () => window.matchMedia("(prefers-reduced-motion: reduce)").matches;

/**
 * The leave hook of the Transition around a dialog: its backdrop fades out and the dialog sinks a
 * little. By now the dialog itself is gone (focus, Escape and its data); only the picture is left,
 * so it takes no clicks. A timer ends it, since animations stand still while the window is hidden.
 */
export function dialogLeave(el: Element, done: () => void) {
  if (still()) return done();
  const backdrop = el as HTMLElement;
  backdrop.inert = true;
  backdrop.style.pointerEvents = "none";
  const how = { duration: LEAVE_MS, easing: "ease-in", fill: "forwards" } as const;
  backdrop.animate([{ opacity: 1 }, { opacity: 0 }], how);
  backdrop.firstElementChild?.animate([{ transform: "none" }, { transform: "translateY(0.25rem) scale(0.98)" }], how);
  setTimeout(done, LEAVE_MS);
}

/**
 * A spring that was pulled and let go: it swings past the middle again and again, each time about a
 * third less, until it rests. How far (rem) at which part of the time; `gm-shake` in style.css is the same.
 */
const SPRING = [[0, 0], [0.08, -0.5], [0.25, 0.34], [0.42, -0.23], [0.58, 0.15], [0.75, -0.1], [0.92, 0.05], [1, 0]].map(
  ([offset, x], i) => ({ offset, transform: `translateX(${x}rem)`, easing: i ? "ease-in-out" : "ease-out" }),
);

/** A springy "no": what was asked for failed, or this is the field to look at. Heard without the motion too. */
export function shake(el: Element) {
  knock();
  if (still() || el.getAnimations().some((a) => a.id === "shake")) return;
  el.animate(SPRING, { duration: 333, id: "shake" });
}

/**
 * When what is in the dialog changes its height (content arrived, an error showed), it grows or
 * shrinks there instead of jumping. Not when the window changed size, nor while someone types in a
 * text box that grows with its lines.
 */
export function useSmoothHeight(el: Ref<HTMLElement | null | undefined>) {
  let height = 0;
  let windowSize = "";
  let running: Animation | null = null;
  let observer: ResizeObserver | null = null;

  function settle() {
    const box = el.value;
    if (!box || running) return;
    const now = box.offsetHeight;
    const size = `${window.innerWidth} ${window.innerHeight}`;
    const from = height;
    const jump = !from || size !== windowSize || still() || document.activeElement?.tagName === "TEXTAREA";
    height = now;
    windowSize = size;
    if (jump || Math.abs(now - from) < 2) return;
    // Not watched while it moves: a watched size that changes again at once is an error to the browser.
    observer?.unobserve(box);
    // No scroll bar in between: the body is cut off only until there is room for it.
    box.dataset.resizing = "";
    running = box.animate([{ height: `${from}px` }, { height: `${now}px` }], OPEN);
    running.onfinish = running.oncancel = () => {
      running = null;
      delete box.dataset.resizing;
      // More may have arrived on the way; being watched again tells.
      observer?.observe(box);
    };
  }

  onMounted(() => {
    if (!el.value) return;
    observer = new ResizeObserver(settle);
    observer.observe(el.value);
  });
  onBeforeUnmount(() => {
    observer?.disconnect();
    if (running) running.onfinish = running.oncancel = null;
  });
}
