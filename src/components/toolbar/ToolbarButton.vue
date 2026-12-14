<script setup lang="ts">
// Element: the one button of the toolbar. Every control up there (repository, branch, Sync, Pull,
// Push, Undo, Reshape, Open in IDE, account, Settings) is this. Its look is the app's button
// (style.css: default, .primary, .icon, .pressed); this adds the toolbar's height, the icon and
// labels that give way when the toolbar is narrow.
import type { Component } from "vue";

defineProps<{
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
}>();
</script>

<template>
  <button
    class="tb"
    :class="{ primary, pressed: pressed || open, icon: iconOnly, collapse: collapse === true, 'collapse-late': collapse === 'late' }"
    :aria-pressed="pressed === undefined ? undefined : pressed"
    :aria-expanded="open === undefined ? undefined : open"
    :aria-label="iconOnly || collapse ? label : undefined"
  >
    <slot name="lead">
      <component :is="icon" v-if="icon" class="ico" :size="15" :stroke-width="1.75" aria-hidden="true" />
    </slot>
    <span v-if="!iconOnly && (label || $slots.default)" class="text"><slot>{{ label }}</slot></span>
    <slot name="trail" />
  </button>
</template>

<style scoped>
.tb {
  flex: none;
  min-width: 0;
  height: var(--h-tool);
  padding: 0 var(--s8);
}

/* Toolbar buttons are quiet: text and icon on the bar, a soft tint on hover, no edge. Primary and
   pressed keep the shared look. */
.tb:not(.primary, .pressed) {
  border-color: transparent;
  background: transparent;
}

.tb:not(.primary, .pressed):hover:not(:disabled) {
  border-color: transparent;
  background: color-mix(in srgb, var(--text) 8%, transparent);
}

.tb.icon {
  width: var(--h-tool);
  padding: 0;
}

.ico {
  flex: none;
}

.text {
  display: inline-flex;
  align-items: baseline;
  gap: var(--s5);
  min-width: 0;
}

/* A narrow window keeps the icons of the secondary buttons and drops their labels. */
@container toolbar (max-width: 80rem) {
  .tb.collapse .text {
    display: none;
  }

  .tb.collapse {
    min-width: var(--h-tool);
    padding: 0 var(--s5);
  }
}

@container toolbar (max-width: 60rem) {
  .tb.collapse-late .text {
    display: none;
  }

  .tb.collapse-late {
    min-width: var(--h-tool);
    padding: 0 var(--s5);
  }
}
</style>
