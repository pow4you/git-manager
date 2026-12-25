<script setup lang="ts">
// Box: one version of a picture or video at the stage's zoom and place (src/composables/useStage.ts);
// the slot fills it. Dragging moves it, a pinch or Ctrl and the wheel zooms, the wheel alone moves
// a picture larger than the pane. `size`: this version's own size, when the other's differs.
import { computed, onBeforeUnmount, onMounted, ref } from "vue";
import type { Size } from "@/composables/useStage";
import { useStage } from "@/composables/useStage";

const props = defineProps<{ size: Size; label?: string }>();
const stage = useStage();
const el = ref<HTMLElement | null>(null);

const place = computed(() => ({
  width: `${props.size.w * stage.scale}px`,
  height: `${props.size.h * stage.scale}px`,
  transform: `translate(${stage.x}px, ${stage.y}px)`,
}));
const lines = computed(() => ({ backgroundSize: `${stage.scale}px ${stage.scale}px` }));

const at = (e: { clientX: number; clientY: number }) => {
  const r = el.value!.getBoundingClientRect();
  return [e.clientX - r.left, e.clientY - r.top] as const;
};
function wheel(e: WheelEvent) {
  const larger = stage.box.w * stage.scale > el.value!.clientWidth + 1 || stage.box.h * stage.scale > el.value!.clientHeight + 1;
  const zoom = e.ctrlKey || e.metaKey;
  if (!zoom && !larger) return;
  e.preventDefault();
  e.stopPropagation();
  if (zoom) stage.zoomTo(stage.scale * Math.exp(-e.deltaY * 0.01), ...at(e));
  else stage.pan(-e.deltaX, -e.deltaY);
}
// The Mac's web view reports a pinch as a gesture instead of a wheel.
type Gesture = Event & { scale: number; clientX: number; clientY: number };
let before = 1;
function gesture(e: Event) {
  e.preventDefault();
  const g = e as Gesture;
  if (g.type === "gesturestart") before = stage.scale;
  else stage.zoomTo(before * g.scale, ...at(g));
}
const GESTURES = ["gesturestart", "gesturechange"];

onMounted(() => {
  stage.measure(el.value!);
  el.value!.addEventListener("wheel", wheel, { passive: false });
  for (const g of GESTURES) el.value!.addEventListener(g, gesture, { passive: false });
});
onBeforeUnmount(() => {
  el.value?.removeEventListener("wheel", wheel);
  for (const g of GESTURES) el.value?.removeEventListener(g, gesture);
});

function drag(e: PointerEvent) {
  if (e.button === 0) (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
}
function move(e: PointerEvent) {
  if ((e.currentTarget as HTMLElement).hasPointerCapture(e.pointerId)) stage.pan(e.movementX, e.movementY);
}
</script>

<template>
  <div ref="el" class="relative min-w-0 min-h-0 overflow-hidden cursor-grab active:cursor-grabbing touch-none select-none" @pointerdown="drag" @pointermove="move">
    <div class="absolute top-0 left-0 origin-top-left *:block *:size-full" :style="place">
      <slot />
      <div v-if="stage.gridShown" class="pixel-grid absolute inset-0 pointer-events-none" :style="lines" />
    </div>
    <span v-if="label" class="absolute top-8 left-8 px-5 rounded-full bg-bg border border-border text-10 leading-pill pointer-events-none">{{ label }}</span>
  </div>
</template>
