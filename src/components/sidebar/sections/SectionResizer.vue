<script setup lang="ts">
// Element: the lower edge of an open section; dragging it sets the section's height, which is
// kept per repository. Double-click gives the section its natural height back.
import { t } from "@/i18n";
import type { SectionId } from "@/stores/sidebarSections";
import { useSidebarSectionsStore } from "@/stores/sidebarSections";

const props = defineProps<{ id: SectionId }>();
const sections = useSidebarSectionsStore();

function start(e: PointerEvent) {
  const handle = e.currentTarget as HTMLElement;
  const section = handle.parentElement;
  if (!section) return;
  const top = section.getBoundingClientRect().top;
  handle.setPointerCapture(e.pointerId);
  const move = (ev: PointerEvent) => sections.setHeight(props.id, Math.max(48, ev.clientY - top));
  const up = () => {
    handle.removeEventListener("pointermove", move);
    handle.removeEventListener("pointerup", up);
  };
  handle.addEventListener("pointermove", move);
  handle.addEventListener("pointerup", up);
}

function reset() {
  sections.clearHeight(props.id);
}
</script>

<template>
  <!-- The ::before is a taller grab area than the visible line. -->
  <div
    class="relative shrink-0 h-px mt-2 mx-13 cursor-row-resize bg-border transition-colors hover:bg-accent active:bg-accent before:absolute before:inset-x-0 before:inset-y-[-0.25rem] before:z-1"
    role="separator"
    aria-orientation="horizontal"
    :title="t('sidebar.resizeSection')"
    @pointerdown.prevent="start"
    @dblclick="reset"
  />
</template>
