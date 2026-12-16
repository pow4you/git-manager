<script setup lang="ts">
// Element: a horizontal bar between two rows of its parent; dragging it sets the top row's share
// of the parent's height (v-model, 0.15 to 0.85). It can be grabbed a little above and below the
// line it draws.
import { t } from "@/i18n";

const ratio = defineModel<number>({ required: true });

function start(e: PointerEvent) {
  const target = e.currentTarget as HTMLElement;
  const box = target.parentElement?.getBoundingClientRect();
  if (!box) return;
  target.setPointerCapture(e.pointerId);
  const move = (ev: PointerEvent) => {
    ratio.value = Math.min(0.85, Math.max(0.15, (ev.clientY - box.top) / box.height));
  };
  const up = () => {
    target.removeEventListener("pointermove", move);
    target.removeEventListener("pointerup", up);
  };
  target.addEventListener("pointermove", move);
  target.addEventListener("pointerup", up);
}
</script>

<template>
  <div
    class="relative cursor-row-resize bg-border transition-colors hover:bg-accent active:bg-accent before:absolute before:inset-x-0 before:inset-y-[-0.25rem] before:z-1"
    role="separator" aria-orientation="horizontal" :title="t('history.resize')" @pointerdown.prevent="start" />
</template>
