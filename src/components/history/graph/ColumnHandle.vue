<script setup lang="ts">
// Element: the drag handle on the left edge of a graph column's header. Dragging left widens the
// column (the message column gives way).
import { t } from "@/i18n";

const props = defineProps<{ width: number }>();
const emit = defineEmits<{ resize: [width: number] }>();

function start(e: PointerEvent) {
  const x0 = e.clientX;
  const w0 = props.width;
  const el = e.currentTarget as HTMLElement;
  el.setPointerCapture(e.pointerId);
  const move = (m: PointerEvent) => emit("resize", w0 + (x0 - m.clientX));
  const end = () => {
    el.removeEventListener("pointermove", move);
    el.removeEventListener("pointerup", end);
  };
  el.addEventListener("pointermove", move);
  el.addEventListener("pointerup", end);
}
</script>

<template>
  <span class="handle" role="separator" :title="t('history.columns.resize')" @pointerdown.prevent.stop="start" />
</template>

<style scoped>
.handle {
  position: absolute;
  top: 0;
  bottom: 0;
  left: 0;
  width: 0.5rem;
  cursor: col-resize;
}

/* The line is the column's left edge, where its cells start in every row. */
.handle::after {
  content: "";
  position: absolute;
  top: 0.25rem;
  bottom: 0.25rem;
  left: 0;
  border-left: 1px solid var(--border);
}
</style>
