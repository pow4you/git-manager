<script setup lang="ts">
// Box: the header line of a sidebar section: chevron, name, count, and its buttons (the slot) on
// the right. Click folds it, double-click gives it the whole height, right-click opens the
// sidebar's menu (hide sections, restore heights).
import { t } from "@/i18n";
import { openSectionsMenu } from "@/menus";
import type { SectionId } from "@/stores/sidebarSections";
import { useSidebarSectionsStore } from "@/stores/sidebarSections";
import FoldChevron from "@/components/ui/tree/FoldChevron.vue";
import ItemCount from "@/components/ui/ItemCount.vue";

const props = defineProps<{ id: SectionId; title: string; count: number }>();
const sections = useSidebarSectionsStore();

// Folding waits a moment for a second click: folding at once would move the sections below, and
// the second click of a double-click would land on something else.
let pending: ReturnType<typeof setTimeout> | undefined;
function click(e: MouseEvent) {
  clearTimeout(pending);
  if (e.detail > 1) return;
  pending = setTimeout(() => sections.toggle(props.id), 220);
}
function dblclick() {
  clearTimeout(pending);
  sections.toggleMaximized(props.id);
}
</script>

<template>
  <div
    class="section-bar"
    role="button"
    tabindex="0"
    :aria-expanded="sections.isOpen(id)"
    :title="t(sections.maximized === id ? 'sidebar.sectionBar.restore' : 'sidebar.sectionBar.hint')"
    @click="click"
    @dblclick="dblclick"
    @keydown.enter.prevent="sections.toggle(props.id)"
    @contextmenu.prevent.stop="openSectionsMenu($event.clientX, $event.clientY, props.id)"
  >
    <FoldChevron :open="sections.isOpen(id)" />
    <span class="title">{{ title }}</span>
    <ItemCount :count="count" />
    <span class="actions" @click.stop @dblclick.stop><slot /></span>
  </div>
</template>

<style scoped>
.section-bar {
  flex: none;
  display: flex;
  align-items: center;
  gap: var(--s3);
  height: var(--row-height);
  padding: 0 var(--s13) 0 var(--s3);
  font-size: var(--fs-xs);
  font-weight: 600;
  text-transform: uppercase;
  letter-spacing: 0.04em;
  color: var(--text-muted);
  cursor: default;
  user-select: none;
}

.section-bar:hover {
  color: var(--text);
}

.title {
  white-space: nowrap;
}

.actions {
  display: inline-flex;
  align-items: center;
  gap: var(--s2);
  margin-left: auto;
  text-transform: none;
  letter-spacing: 0;
}
</style>
