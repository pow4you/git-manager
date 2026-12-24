// What is below something that goes away springs up into its place, rather than jumping there.
// Mark what may move with `data-springs`. Call `springUp` while everything is still in its old place.
import { nextTick } from "vue";

/** Past the new place and back, on the app's step for larger moves. */
const SPRING = { duration: 666, easing: "cubic-bezier(0.3, 1.6, 0.5, 1)" };

export async function springUp(root: HTMLElement) {
  if (window.matchMedia("(prefers-reduced-motion: reduce)").matches) return;
  const top = (el: Element) => el.getBoundingClientRect().top;
  const before = [...root.querySelectorAll<HTMLElement>("[data-springs]")].map((el) => ({ el, was: top(el) }));
  await nextTick();
  const moved = new Map(before.filter(({ el }) => el.isConnected).map(({ el, was }) => [el, was - top(el)]));
  for (const [el, by] of moved) {
    // Inside something that moves too, only the difference is left to do.
    const around = el.parentElement?.closest<HTMLElement>("[data-springs]");
    const left = by - ((around && moved.get(around)) ?? 0);
    if (Math.abs(left) > 0.5) el.animate([{ transform: `translateY(${left}px)` }, { transform: "none" }], SPRING);
  }
}
