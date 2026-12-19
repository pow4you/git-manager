<script setup lang="ts">
// Element: the one button of the toolbar. Every control up there (repository, branch, Sync, Pull,
// Push, Undo, Reshape, Open in IDE, account, Settings) is this: the app's Button, quiet on the
// bar, at the toolbar's height, with labels that give way when the toolbar is narrow. A class from
// the box wins over these (cn).
import type { Component } from "vue";
import { useAttrs } from "vue";
import { cn } from "@/cn";
import Button from "@/components/ui/Button.vue";

defineOptions({ inheritAttrs: false });
const props = defineProps<{
  /** A lucide icon drawn before the label; the "lead" slot replaces it (an avatar). */
  icon?: Component;
  /** Shown as text; also the accessible name when the label is hidden. */
  label?: string;
  /** A toggle that is on (Settings shown): tinted, and announced as pressed. */
  pressed?: boolean;
  /** A dropdown that is open: tinted like pressed, announced as expanded. */
  open?: boolean;
  /** Filled with the accent: the step to take next. */
  primary?: boolean;
  /** Square, icon only. */
  iconOnly?: boolean;
  /** Drops the label when the toolbar is narrow (below 80rem), keeping the icon; "late" waits
   *  until it is very narrow (below 60rem), for the buttons used most. */
  collapse?: boolean | "late";
  /** A shorter label ("Open") for the middle step: the full label above 80rem, this one down to
   *  60rem, then the icon alone. Implies the late collapse. */
  short?: string;
  /** One part of a split control (Sync | Pull | Push): full height, no edge or corners, and a
   *  hairline before it when the part before is one too. */
  segment?: boolean;
}>();
const attrs = useAttrs();

const BASE = "flex-none min-w-0 h-tool py-0 px-8";
/** Quiet on the bar: a soft tint on hover, no edge. Primary and pressed keep Button's look. */
const QUIET_HOVER = "hover:enabled:bg-[color-mix(in_srgb,var(--text)_8%,transparent)]";
const SEGMENT = "h-full px-[0.625rem] border-0 rounded-none";
const SEGMENT_QUIET = "[&+&]:shadow-[inset_0.0625rem_0_0_color-mix(in_srgb,var(--text)_10%,transparent)] hover:enabled:bg-[color-mix(in_srgb,var(--text)_6%,transparent)]";
/** Narrow: a little less padding, except in a split control, which keeps its own. */
const NARROW = "@max-[80rem]/toolbar:min-w-tool @max-[80rem]/toolbar:px-5";
const NARROW_LATE = "@max-[60rem]/toolbar:min-w-tool @max-[60rem]/toolbar:px-5";
const NARROW_SEGMENT = "@max-[80rem]/toolbar:min-w-tool";
const NARROW_LATE_SEGMENT = "@max-[60rem]/toolbar:min-w-tool";

/** How far the label holds: a short label keeps the button until the late step. */
const collapseAt = () => (props.short ? "late" : props.collapse);

function classes() {
  const quiet = !props.primary && !props.pressed && !props.open;
  return cn(
    BASE,
    quiet && QUIET_HOVER,
    props.iconOnly && "w-tool px-0",
    collapseAt() === true && (props.segment ? NARROW_SEGMENT : NARROW),
    collapseAt() === "late" && (props.segment ? NARROW_LATE_SEGMENT : NARROW_LATE),
    props.segment && SEGMENT,
    props.segment && (quiet ? SEGMENT_QUIET : "shadow-none"),
    attrs.class as string,
  );
}
</script>

<template>
  <Button
    :variant="primary ? 'primary' : 'quiet'"
    :pressed="pressed || open"
    :icon="iconOnly"
    v-bind="{ ...attrs, class: classes() }"
    :aria-pressed="pressed === undefined ? undefined : pressed"
    :aria-expanded="open === undefined ? undefined : open"
    :aria-label="iconOnly || collapseAt() ? label : undefined"
  >
    <slot name="lead">
      <component :is="icon" v-if="icon" class="flex-none" :size="15" :stroke-width="1.75" aria-hidden="true" />
    </slot>
    <span
      v-if="!iconOnly && (label || $slots.default)"
      class="inline-flex items-baseline gap-5 min-w-0"
      :class="[(collapse === true || short) && '@max-[80rem]/toolbar:hidden', collapse === 'late' && !short && '@max-[60rem]/toolbar:hidden']"
      ><slot>{{ label }}</slot></span
    >
    <span v-if="short && !iconOnly" class="hidden @max-[80rem]/toolbar:inline @max-[60rem]/toolbar:hidden" aria-hidden="true">{{ short }}</span>
    <slot name="trail" />
  </Button>
</template>
