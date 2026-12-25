<script setup lang="ts">
// Element: the app's one button; what it says comes in the slot.
//   variant  default: raised, with a clear edge · primary: the next step · ok: the way back
//            in, green · danger · quiet: no fill or edge until hovered, for buttons in rows · tab: one of a row of choices · link
//   icon     square, for an icon alone (give it a title)
//   pressed  a toggle that is on, or a dropdown that is open
//   active   the chosen tab
// One line only: where there is no room its words end in "…", and the tooltip (src/tooltip.ts) has
// them in full. Its colours are mixed from the surface's own text and background, so it reads on
// the sidebar and toolbar too. The box places and sizes it with plain classes, which win over the
// button's own (cn), and other attributes (title, type, @click, disabled) go on the <button>.
import type { VNode } from "vue";
import { h, Text, useAttrs, useSlots } from "vue";
import { cn } from "@/cn";

defineOptions({ inheritAttrs: false });
const props = withDefaults(
  defineProps<{ variant?: "default" | "primary" | "ok" | "danger" | "quiet" | "tab" | "link"; icon?: boolean; pressed?: boolean; active?: boolean }>(),
  { variant: "default" },
);
const attrs = useAttrs();
const slots = useSlots();

/** What is in the slot, with bare words in an element of their own: only an element can end in "…". */
function content(): VNode[] {
  return (slots.default?.({}) ?? []).flatMap((node: VNode) => {
    if (node.type !== Text) return [node];
    const words = String(node.children).trim();
    return words ? [h("span", { class: "min-w-0 overflow-hidden text-ellipsis", "data-words": "" }, words)] : [];
  });
}

const BASE =
  "inline-flex max-w-full items-center justify-center gap-5 py-5 px-13 border rounded-8 font-[family-name:inherit] text-[length:inherit] leading-[inherit] font-medium whitespace-nowrap cursor-pointer transition active:enabled:scale-97 disabled:opacity-50 disabled:cursor-default focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-accent";

const LOOK = {
  default: "bg-btn border-btn-edge text-fg hover:enabled:bg-btn-hover hover:enabled:border-btn-edge-hover active:enabled:bg-btn-active",
  quiet: "bg-transparent border-transparent text-fg hover:enabled:bg-quiet-hover",
  tab: "bg-transparent border-transparent text-fg hover:enabled:bg-tab-hover",
  primary: "bg-accent border-accent text-accent-contrast shadow-primary hover:enabled:brightness-108",
  ok: "bg-ok border-ok text-accent-contrast hover:enabled:brightness-108",
  danger: "bg-danger border-danger text-accent-contrast hover:enabled:brightness-108",
  link: "p-0 border-0 bg-transparent text-accent",
};
const PRESSED = "bg-pressed border-pressed-edge text-pressed-text";
const ACTIVE_TAB = "bg-bg border-btn-edge text-fg font-semibold";
const ICON = "shrink-0 aspect-square p-0";

function classes() {
  const look = props.pressed ? PRESSED : props.variant === "tab" && props.active ? ACTIVE_TAB : LOOK[props.variant];
  return cn(BASE, look, props.icon && ICON, attrs.class);
}
</script>

<template>
  <button data-button :data-variant="variant" v-bind="{ ...attrs, class: classes() }">
    <component :is="node" v-for="(node, i) in content()" :key="i" />
  </button>
</template>
