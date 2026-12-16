import { extendTailwindMerge } from "tailwind-merge";
import { normalizeClass } from "vue";

// Joins class lists the way Vue does (strings, arrays, { name: on }), then lets a later class win
// over an earlier one of the same kind: cn("p-5 text-fg", "p-0 text-muted") is "p-0 text-muted".
// A ui/ element puts its own classes first and the box's last, so a box can change a button's size
// or colour with a plain class. tailwind-merge is told our scale (src/style.css, @theme), so it
// knows text-13 is a size and text-muted a colour. Our text sizes set only the size (no line
// height, unlike Tailwind's own), so a size class does not replace a leading class.

const twMerge = extendTailwindMerge({
  extend: {
    theme: {
      text: ["10", "12", "13", "16", "21", "26", "34"],
      spacing: ["pill", "line", "row", "fold", "control", "tool", "bar"],
      radius: ["8", "13"],
      shadow: ["btn", "pop", "dialog", "primary"],
      leading: ["none", "phi", "line", "pill", "row"],
      animate: ["fade", "pop", "drop", "arrive", "fade-up", "spin"],
    },
  },
  override: {
    conflictingClassGroups: { "font-size": [] },
  },
});

export function cn(...classes: unknown[]): string {
  return twMerge(normalizeClass(classes));
}
