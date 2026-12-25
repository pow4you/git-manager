// How search everything opens: the toolbar's search field moves to the middle and grows into it, and
// goes back there when it closes. With reduced motion, or without the field, it is just there.
import { LEAVE_MS, dialogLeave, OPEN, still } from "./dialogMotion";

/** The palette as small as the field and at its place; and as it is. It stands in the middle of its
 * backdrop, so it widens to both sides, and its own field stays on its left the whole way. */
function between(palette: Element): Keyframe[] | null {
  const bar = document.querySelector("[data-search-bar]")?.getBoundingClientRect();
  if (!bar?.width) return null;
  const box = palette.getBoundingClientRect();
  const x = bar.left + bar.width / 2 - (box.left + box.width / 2);
  const cut = { overflow: "hidden" };
  return [
    { ...cut, transform: `translate(${x}px, ${bar.top - box.top}px)`, width: `${bar.width}px`, height: `${bar.height}px`, padding: "0", borderRadius: "0.5rem" },
    { ...cut, transform: "none", width: `${box.width}px`, height: `${box.height}px` },
  ];
}

/** The enter hook of the Transition around the search: `el` is its backdrop. */
export function growFromBar(el: Element) {
  const palette = el.querySelector(".palette");
  const way = palette && !still() && between(palette);
  if (!way) return;
  palette.animate(way, OPEN);
  el.animate([{ backgroundColor: "transparent" }, {}], OPEN);
}

/** The leave hook: back into the field, as quickly as a dialog leaves. */
export function shrinkToBar(el: Element, done: () => void) {
  const palette = el.querySelector(".palette");
  const way = palette && !still() && between(palette);
  if (!way) return dialogLeave(el, done);
  const backdrop = el as HTMLElement;
  backdrop.inert = true;
  backdrop.style.pointerEvents = "none";
  const how = { duration: LEAVE_MS, easing: "ease-in", fill: "forwards" } as const;
  palette.animate(way.reverse(), how);
  backdrop.animate([{}, { backgroundColor: "transparent" }], how);
  setTimeout(done, LEAVE_MS);
}
