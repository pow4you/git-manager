<script setup lang="ts">
// Box: one section of the sidebar: its header line (with its buttons, the `actions` slot) and,
// while open, its rows (the default slot), which scroll on their own. An open section is as tall
// as its rows unless its lower edge was dragged; when they do not all fit, the long ones give way.
import { computed, watchEffect } from "vue";
import type { SectionId } from "@/stores/sidebarSections";
import { leastRows } from "@/sidebarRoom";
import { useSidebarSectionsStore } from "@/stores/sidebarSections";
import SectionBar from "./SectionBar.vue";
import SectionResizer from "./SectionResizer.vue";

const props = defineProps<{
  id: SectionId;
  title: string;
  count: number;
  /** Rows it shows, where that is not one per item: folders and headings. */
  rows?: number;
}>();
const sections = useSidebarSectionsStore();

const open = computed(() => sections.isOpen(props.id));
const rows = computed(() => props.rows ?? props.count);
watchEffect(() => sections.setRows(props.id, rows.value));
const style = computed(() => {
  if (!open.value) return { flex: "none" };
  // However little room there is, the header and a few rows stay visible.
  const few = `calc(var(--row-height) * ${1 + leastRows(props.id, rows.value)} + var(--s8))`;
  const minHeight = props.id === "local" && !sections.height("local") && sections.localLeast ? `${sections.localLeast}px` : few;
  if (sections.maximized === props.id) return { flex: "1 1 auto", minHeight };
  const h = sections.height(props.id);
  return { flex: h ? `0 1 ${h}px` : "0 1 auto", minHeight };
});
</script>

<template>
  <section class="sidebar-section flex flex-col min-h-row" :class="{ open }" :style="style" :data-section="id">
    <SectionBar :id="id" :title="title" :count="count"><slot name="actions" /></SectionBar>
    <div v-if="open" class="flex-auto min-h-0 overflow-auto pb-3"><slot /></div>
    <SectionResizer v-if="open && !sections.maximized" :id="id" />
  </section>
</template>
