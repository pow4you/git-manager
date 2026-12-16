<script setup lang="ts">
// Element: the drag handle on the left edge of a graph column's header. Dragging left widens the
// column (the message column gives way). Its line is the column's left edge, where the column's
// cells start in every row.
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
  <span
    class="absolute inset-y-0 left-0 w-8 cursor-col-resize after:absolute after:inset-y-[0.25rem] after:left-0 after:border-l after:border-border"
    role="separator" :title="t('history.columns.resize')" @pointerdown.prevent.stop="start" />
</template>
