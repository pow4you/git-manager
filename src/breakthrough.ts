// A section of a progress bar finishes: the line breaks through the barrier at its end, bubbles
// stream back to the left, and the freed line shoots on into the next section.

/** The line hits the barrier first: as long as a finished section takes to fill up. */
const HIT = 111;
const OUT = "cubic-bezier(0.1, 0.8, 0.2, 1)";
/** One colour, a little off the line's own so bubbles show in front of it. */
const COLOR = "color-mix(in srgb, var(--accent) 65%, var(--text))";

/** A piece of the show in `box`, gone when its flight is over. */
function piece(box: HTMLElement, style: Partial<CSSStyleDeclaration>, frames: Keyframe[], timing: KeyframeAnimationOptions) {
  const el = document.createElement("span");
  Object.assign(el.style, { position: "absolute", pointerEvents: "none", zIndex: "50", opacity: "0", ...style });
  box.append(el);
  const flight = el.animate(frames, timing);
  flight.onfinish = flight.oncancel = () => el.remove();
}

/** The barrier itself: it bulges the way the line pushes, and bursts. */
function barrier(section: HTMLElement, strength: number) {
  piece(
    section,
    { right: "-3px", top: "50%", width: "3px", height: `${13 + 8 * strength}px`, borderRadius: "3px", background: COLOR },
    [
      { transform: "translate(0, -50%) scaleY(0.4)", opacity: 0 },
      { transform: "translate(2px, -50%) scaleY(1)", opacity: 1, offset: 0.3 },
      { transform: "translate(5px, -50%) scale(2, 0.2)", opacity: 0 },
    ],
    { duration: 333, easing: "ease-out" },
  );
}

/** Bubbles drift back over the line, bobbing up and down, and pop. */
function bubbles(section: HTMLElement, strength: number) {
  const count = Math.round(8 + 8 * strength);
  for (let i = 0; i < count; i++) {
    const size = 3 + Math.random() * (3 + 2 * strength);
    const far = (21 + 55 * strength) * (0.35 + Math.random() * 0.9);
    // Half of them above the line, half below.
    const side = (i % 2 ? 1 : -1) * (3 + Math.random() * (5 + 5 * strength));
    piece(
      section,
      { right: "0", top: `calc(50% - ${size / 2}px)`, width: `${size}px`, height: `${size}px`, borderRadius: "50%", background: COLOR },
      [
        { transform: "translate(0, 0) scale(0.4)", opacity: 1 },
        { transform: `translate(${-far * 0.55}px, ${side}px) scale(1)`, opacity: 0.9, offset: 0.35 },
        { transform: `translate(${-far * 0.85}px, ${side * 0.6}px) scale(0.9)`, opacity: 0.7, offset: 0.75 },
        { transform: `translate(${-far}px, ${side * 1.2}px) scale(1.4)`, opacity: 0 },
      ],
      { duration: 666, delay: Math.random() * HIT, easing: OUT },
    );
  }
}

/**
 * The boost: a streak shoots into the next section and fades, further every time. It is light only,
 * the line below still shows what is really done.
 */
function boost(next: HTMLElement, strength: number) {
  const reach = 0.45 + 0.45 * strength;
  piece(
    next,
    {
      inset: "0",
      transformOrigin: "left",
      borderRadius: "3px",
      background: `linear-gradient(to right, transparent, ${COLOR})`,
    },
    [
      { transform: "scale(0, 1)", opacity: 1 },
      { transform: `scale(${reach * 0.85}, 1.6)`, opacity: 1, offset: 0.35 },
      { transform: `scale(${reach}, 1)`, opacity: 0 },
    ],
    { duration: 666, easing: OUT },
  );
}

/** `strength` (0 to 1) grows from section to section; `next` is missing after the last one. */
export function breakThrough(section: HTMLElement, next: HTMLElement | undefined, strength: number) {
  if (window.matchMedia("(prefers-reduced-motion: reduce)").matches) return;
  setTimeout(() => {
    barrier(section, strength);
    bubbles(section, strength);
    if (next) boost(next, strength);
  }, HIT);
}
