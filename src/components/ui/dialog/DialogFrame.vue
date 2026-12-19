<script setup lang="ts">
// Box: the backdrop and the frame of a dialog; what is in it comes in the slot. Escape and a click
// on the backdrop close it unless it is busy. `width` (and a fixed `height`) are in rem, at most
// `vw` of the window wide and `vh` high.
//
// Behaviour comes from Reka UI's Dialog: focus stays inside while it is open and goes back to what
// opened it, and the rest of the app is hidden from screen readers. Escape stays with our layer
// stack (src/layers.ts), so an open menu closes before the dialog under it; DialogHeader's title
// names the dialog. Each time `shake` goes up the frame shakes once: what was asked for failed.
import { DialogContent, DialogRoot } from "reka-ui";
import { nextTick, ref, watch } from "vue";
import { useEscapeLayer } from "@/layers";

const props = withDefaults(defineProps<{ label: string; busy?: boolean; width?: number; height?: number; vw?: number; vh?: number; shake?: number }>(), {
  width: 30,
  vw: 94,
  vh: 88,
});
const emit = defineEmits<{ close: [] }>();

const close = () => !props.busy && emit("close");

// The class comes off and back on, so the animation runs again for every failure.
const shaking = ref(false);
watch(
  () => props.shake,
  async () => {
    shaking.value = false;
    await nextTick();
    requestAnimationFrame(() => (shaking.value = true));
  },
);
useEscapeLayer(close);

/** A field or button marked `autofocus` gets the focus when the dialog opens, else the first one. */
function focusOnOpen(e: Event) {
  const marked = (e.target as HTMLElement | null)?.querySelector<HTMLElement>("[autofocus]");
  if (!marked) return;
  e.preventDefault();
  marked.focus();
}
</script>

<template>
  <DialogRoot :open="true" @update:open="(open) => !open && close()">
    <div class="fixed inset-0 z-50 grid place-items-center bg-backdrop animate-fade">
      <DialogContent
        class="dialog flex flex-col bg-bg text-fg border border-border rounded-13 shadow-dialog outline-none"
        :class="shaking ? 'animate-shake' : 'animate-pop'"
        @animationend="shaking = false"
        :aria-label="label"
        :aria-describedby="undefined"
        :style="{
          width: `min(${width}rem, ${vw}vw)`,
          ...(height ? { height: `min(${height}rem, ${vh}vh)` } : { maxHeight: `${vh}vh` }),
        }"
        @open-auto-focus="focusOnOpen"
        @escape-key-down="(e: KeyboardEvent) => e.preventDefault()"
      >
        <slot />
      </DialogContent>
    </div>
  </DialogRoot>
</template>
