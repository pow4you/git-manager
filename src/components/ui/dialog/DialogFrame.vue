<script setup lang="ts">
// Box: the backdrop and the frame of a dialog; what is in it comes in the slot. Escape and a click
// on the backdrop close it unless it is busy. `width` (and a fixed `height`) are in rem, at most
// `vw` of the window wide and `vh` high.
import { useEscapeLayer } from "@/layers";

const props = withDefaults(defineProps<{ label: string; busy?: boolean; width?: number; height?: number; vw?: number; vh?: number }>(), {
  width: 30,
  vw: 94,
  vh: 88,
});
const emit = defineEmits<{ close: [] }>();

useEscapeLayer(() => !props.busy && emit("close"));
</script>

<template>
  <div class="backdrop" @mousedown.self="!busy && emit('close')">
    <div
      class="dialog"
      role="dialog"
      :aria-label="label"
      :style="{
        width: `min(${width}rem, ${vw}vw)`,
        ...(height ? { height: `min(${height}rem, ${vh}vh)` } : { maxHeight: `${vh}vh` }),
      }"
    >
      <slot />
    </div>
  </div>
</template>

<style scoped>
.backdrop {
  position: fixed;
  inset: 0;
  z-index: 50;
  display: grid;
  place-items: center;
  background: var(--backdrop);
}

.dialog {
  display: flex;
  flex-direction: column;
  background: var(--bg);
  color: var(--text);
  border: 0.0625rem solid var(--border);
  border-radius: var(--radius-lg);
  box-shadow: var(--shadow-dialog);
}
</style>
