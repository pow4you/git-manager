<script setup lang="ts">
// Box: the zoom level in the top right, with −, + and Reset, shown for a few seconds after the
// zoom changes (Ctrl+=, Ctrl+-, Search) so a zoom by accident is noticed and easy to undo. It stays
// while the pointer is on it or it has focus.
import { MinusIcon, PlusIcon, RotateCcwIcon } from "@lucide/vue";
import { onBeforeUnmount, ref, watch } from "vue";
import { t } from "@/i18n";
import { useSettingsStore } from "@/stores/settings";
import { stepZoom, zoomLabel } from "@/zoom";
import Button from "@/components/ui/Button.vue";
import IconButton from "@/components/ui/IconButton.vue";

const SHOWN_MS = 3000;

const settings = useSettingsStore();
const shown = ref(false);
const held = ref(false);
let timer: ReturnType<typeof setTimeout> | undefined;

function hideLater() {
  clearTimeout(timer);
  timer = setTimeout(() => {
    if (!held.value) shown.value = false;
  }, SHOWN_MS);
}

watch(
  () => settings.zoomed,
  () => {
    shown.value = true;
    hideLater();
  },
);

function hold(on: boolean) {
  held.value = on;
  if (!on) hideLater();
}

onBeforeUnmount(() => clearTimeout(timer));
</script>

<template>
  <div
    v-if="shown"
    role="status"
    class="fixed top-[calc(var(--h-bar)+0.5rem)] right-8 z-80 flex items-center gap-3 py-3 pr-3 pl-8 border border-border rounded-8 bg-bg shadow-pop animate-drop"
    @pointerenter="hold(true)"
    @pointerleave="hold(false)"
    @focusin="hold(true)"
    @focusout="hold(false)"
  >
    <span class="min-w-[3.5rem] font-medium tabular-nums">{{ zoomLabel(settings.values.zoom) }}</span>
    <IconButton :title="t('menus.app.zoomOut', { level: zoomLabel(stepZoom(settings.values.zoom, -1)) })" :disabled="stepZoom(settings.values.zoom, -1) === settings.values.zoom" @click="settings.zoom(-1)">
      <MinusIcon :size="14" aria-hidden="true" />
    </IconButton>
    <IconButton :title="t('menus.app.zoomIn', { level: zoomLabel(stepZoom(settings.values.zoom, 1)) })" :disabled="stepZoom(settings.values.zoom, 1) === settings.values.zoom" @click="settings.zoom(1)">
      <PlusIcon :size="14" aria-hidden="true" />
    </IconButton>
    <Button class="py-3 px-8" :disabled="settings.values.zoom === 1" @click="settings.zoom(0)">
      <RotateCcwIcon :size="14" aria-hidden="true" />{{ t("app.zoomReset") }}
    </Button>
  </div>
</template>
