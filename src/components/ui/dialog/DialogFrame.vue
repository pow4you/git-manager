<script setup lang="ts">
// Box: the backdrop and the frame of a dialog; what is in it comes in the slot. Escape and a click
// on the backdrop close it unless it is busy. `width` (and a fixed `height`) are in rem, at most
// `vw` of the window wide and `vh` high.
//
// Behaviour comes from Reka UI's Dialog: focus stays inside while it is open and goes back to what
// opened it, and the rest of the app is hidden from screen readers. Escape stays with our layer
// stack (src/layers.ts), so an open menu closes before the dialog under it; DialogHeader's title
// names the dialog. The backdrop is the outermost element: the dialog host fades it out on close, which
// takes one element. The frame follows its content's height smoothly. How far along the dialog's
// work is has its place at the bottom, under the buttons. Each new `error`, or work that failed, shakes
// the whole dialog once.
import { DialogContent, DialogRoot } from "reka-ui";
import { computed, ref, watch } from "vue";
import DialogProgress from "@/components/progress/DialogProgress.vue";
import { shake, useSmoothHeight } from "@/dialogMotion";
import { useEscapeLayer } from "@/layers";

const props = withDefaults(defineProps<{ label: string; busy?: boolean; width?: number; height?: number; vw?: number; vh?: number; error?: string | null }>(), {
  width: 30,
  vw: 94,
  vh: 88,
});
const emit = defineEmits<{ close: [] }>();

const close = () => !props.busy && emit("close");

useEscapeLayer(close);

const content = ref<{ $el: HTMLElement } | null>(null);
useSmoothHeight(computed(() => content.value?.$el));

const failed = () => content.value && shake(content.value.$el);
watch(
  () => props.error,
  (now) => now && failed(),
);

/** A field or button marked `autofocus` gets the focus when the dialog opens, else the first one. */
function focusOnOpen(e: Event) {
  const marked = (e.target as HTMLElement | null)?.querySelector<HTMLElement>("[autofocus]");
  if (!marked) return;
  e.preventDefault();
  marked.focus();
}
</script>

<template>
  <div class="fixed inset-0 z-50 grid place-items-center bg-backdrop animate-fade">
    <DialogRoot :open="true" @update:open="(open) => !open && close()">
      <DialogContent
        ref="content"
        class="dialog data-resizing:overflow-hidden data-resizing:**:[scrollbar-width:none] flex flex-col bg-bg text-fg border border-border rounded-13 shadow-dialog outline-none animate-pop"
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
        <DialogProgress :busy="busy" @failed="failed" />
      </DialogContent>
    </DialogRoot>
  </div>
</template>
