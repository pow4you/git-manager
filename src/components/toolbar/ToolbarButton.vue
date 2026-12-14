<script setup lang="ts">
// Element: the one button of the toolbar. Every control up there (repository, branch, Sync, Pull,
// Push, Undo, Reshape, Open in IDE, account, Settings) is this, so they share one look: quiet
// until hovered, tinted while pressed or open, filled only for the next step (Push when ahead).
import type { Component } from "vue";

defineProps<{
  /** A lucide icon drawn before the label; the "lead" slot replaces it (an avatar). */
  icon?: Component;
  /** Shown as text; also the accessible name when the label is hidden. */
  label?: string;
  /** Pressed or open (Settings shown, a dropdown open). */
  pressed?: boolean;
  /** Filled with the accent: the step to take next. */
  primary?: boolean;
  /** Square, icon only. */
  iconOnly?: boolean;
  /** Drops the label when the toolbar is narrow, keeping the icon. */
  collapse?: boolean;
}>();
</script>

<template>
  <button
    class="tb"
    :class="{ primary, pressed, 'icon-only': iconOnly, collapse }"
    :aria-pressed="pressed === undefined ? undefined : pressed"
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
  display: inline-flex;
  flex: none;
  align-items: center;
  gap: var(--s5);
  min-width: 0;
  height: var(--h-tool);
  padding: 0 var(--s8);
  border: 0.0625rem solid transparent;
  border-radius: var(--radius);
  background: transparent;
  color: var(--text);
  white-space: nowrap;
}

.tb:hover:not(:disabled) {
  border-color: transparent;
  background: color-mix(in srgb, var(--text) 9%, transparent);
}

.tb.pressed,
.tb.pressed:hover:not(:disabled) {
  background: color-mix(in srgb, var(--accent) 14%, transparent);
  color: var(--accent);
}

.tb.primary,
.tb.primary:hover:not(:disabled) {
  border-color: var(--accent);
  background: var(--accent);
  color: var(--accent-contrast);
}

.tb.primary:hover:not(:disabled) {
  filter: brightness(1.08);
}

.tb.icon-only {
  justify-content: center;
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
    justify-content: center;
    min-width: var(--h-tool);
    padding: 0 var(--s5);
  }
}
</style>
