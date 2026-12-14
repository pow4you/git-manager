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
  <div
    class="resizer"
    role="separator"
    aria-orientation="horizontal"
    :title="t('sidebar.resizeSection')"
    @pointerdown.prevent="start"
    @dblclick="reset"
  />
</template>

<style scoped>
.resizer {
  flex: none;
  position: relative;
  height: 0.0625rem;
  margin: var(--s2) var(--s13) 0;
  cursor: row-resize;
  background: var(--border);
  transition: background-color var(--dur-fast) ease;
}

/* A taller grab area than the visible line. */
.resizer::before {
  content: "";
  position: absolute;
  inset: -0.25rem 0;
  z-index: 1;
}

.resizer:hover,
.resizer:active {
  background: var(--accent);
}
</style>
