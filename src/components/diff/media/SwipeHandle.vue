<script setup lang="ts">
// Element: the line between Before and After in Swipe; dragged, or moved with the arrow keys.
import { ChevronsLeftRightIcon } from "@lucide/vue";
import { useStage } from "@/composables/useStage";
import { t } from "@/i18n";

const stage = useStage();
const set = (to: number) => (stage.amount = Math.min(100, Math.max(0, to)));

function grab(e: PointerEvent) {
  if (e.button === 0) (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
}
function move(e: PointerEvent) {
  const el = e.currentTarget as HTMLElement;
  if (!el.hasPointerCapture(e.pointerId)) return;
  const room = el.parentElement!.getBoundingClientRect();
  set(((e.clientX - room.left) / room.width) * 100);
}
</script>

<template>
  <div
    class="swipe-handle absolute inset-y-0 flex items-center justify-center w-21 -translate-x-1/2 cursor-ew-resize touch-none select-none"
    role="slider"
    tabindex="0"
    aria-valuemin="0"
    aria-valuemax="100"
    :aria-valuenow="Math.round(stage.amount)"
    :aria-label="t('media.swipeAt')"
    :style="{ left: `${stage.amount}%` }"
    @pointerdown="grab"
    @pointermove="move"
    @keydown.left.prevent.stop="set(stage.amount - 5)"
    @keydown.right.prevent.stop="set(stage.amount + 5)"
  >
    <span class="absolute inset-y-0 left-1/2 -translate-x-1/2 border-l-2 border-accent" />
    <span class="relative flex p-2 rounded-full bg-accent text-accent-contrast"><ChevronsLeftRightIcon :size="14" aria-hidden="true" /></span>
  </div>
</template>
