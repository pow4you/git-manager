<script setup lang="ts">
// Box: one section of the sidebar: its header line (with its buttons, the `actions` slot) and,
// while open, its rows (the default slot), which scroll on their own. An open section is as tall
// as its rows unless its lower edge was dragged; when they do not all fit, the long ones give way.
import { computed } from "vue";
import type { SectionId } from "@/stores/sidebarSections";
import { useSidebarSectionsStore } from "@/stores/sidebarSections";
import SectionBar from "./SectionBar.vue";
import SectionResizer from "./SectionResizer.vue";

const props = defineProps<{ id: SectionId; title: string; count: number }>();
const sections = useSidebarSectionsStore();

const open = computed(() => sections.isOpen(props.id));
/** However little room there is, the header and a few rows stay visible: more for local branches. */
const shown = computed(() => Math.min(Math.max(props.count, 1), props.id === "local" ? 5 : 3));
const style = computed(() => {
  if (!open.value) return { flex: "none" };
  const minHeight = `calc(var(--row-height) * ${1 + shown.value} + var(--s8))`;
  if (sections.maximized === props.id) return { flex: "1 1 auto", minHeight };
  const h = sections.height(props.id);
  return { flex: h ? `0 1 ${h}px` : "0 1 auto", minHeight };
});
</script>

<template>
  <section class="sidebar-section" :class="{ open }" :style="style" :data-section="id">
    <SectionBar :id="id" :title="title" :count="count"><slot name="actions" /></SectionBar>
    <div v-if="open" class="rows"><slot /></div>
    <SectionResizer v-if="open && !sections.maximized" :id="id" />
  </section>
</template>

<style scoped>
.sidebar-section {
  display: flex;
  flex-direction: column;
  min-height: var(--row-height);
}

.rows {
  flex: 1 1 auto;
  min-height: 0;
  overflow: auto;
  padding-bottom: var(--s3);
}
</style>
