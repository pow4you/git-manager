// A section of a progress bar finishes: the line breaks through the barrier at its end, bubbles
// burst back to the left, and the freed line runs on into the next section. Quick and small, because
// it is seen many times a day.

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

/** The barrier itself: a thin line that gives way. */
function barrier(section: HTMLElement) {
  piece(
    section,
    { right: "-3px", top: "50%", width: "2px", height: "10px", borderRadius: "2px", background: COLOR },
    [
      { transform: "translate(0, -50%)", opacity: 0.7 },
      { transform: "translate(2px, -50%) scaleY(0.3)", opacity: 0 },
    ],
    { duration: 111, easing: "ease-out" },
  );
}

/** Bubbles burst back to the left all at once: an even fan, every second one flying less far. */
function bubbles(section: HTMLElement, strength: number) {
  const count = 7 + 2 * Math.round(2 * strength);
  const far = 16 + 14 * strength;
  for (let i = 0; i < count; i++) {
    // From up, over left, to down.
    const angle = ((i + 0.5) / count) * Math.PI + Math.PI / 2;
    const reach = i % 2 ? far * 0.65 : far;
    const size = i % 2 ? 3 : 4;
    const [x, y] = [Math.cos(angle) * reach, Math.sin(angle) * reach * 0.6];
    piece(
      section,
      { right: "0", top: `calc(50% - ${size / 2}px)`, width: `${size}px`, height: `${size}px`, borderRadius: "50%", background: COLOR },
      [
        { transform: "translate(0, 0) scale(1)", opacity: 1 },
        { transform: `translate(${x * 0.9}px, ${y * 0.9}px) scale(1)`, opacity: 0.9, offset: 0.6 },
        { transform: `translate(${x}px, ${y}px) scale(0.2)`, opacity: 0 },
      ],
      { duration: 333, easing: OUT },
    );
  }
}

/**
 * The boost: a soft streak runs into the next section and fades, a little further every time. It is
 * light only, the line below still shows what is really done.
 */
function boost(next: HTMLElement, strength: number) {
  const reach = 0.3 + 0.3 * strength;
  piece(
    next,
    {
      inset: "0",
      transformOrigin: "left",
      borderRadius: "3px",
      background: `linear-gradient(to right, transparent, ${COLOR})`,
    },
    [
      { transform: "scaleX(0)", opacity: 0.6 },
      { transform: `scaleX(${reach})`, opacity: 0 },
    ],
    { duration: 333, easing: OUT },
  );
}

/** `strength` (0 to 1) grows from section to section; `next` is missing after the last one. */
export function breakThrough(section: HTMLElement, next: HTMLElement | undefined, strength: number) {
  if (window.matchMedia("(prefers-reduced-motion: reduce)").matches) return;
  setTimeout(() => {
    barrier(section);
    bubbles(section, strength);
    if (next) boost(next, strength);
  }, HIT);
}
