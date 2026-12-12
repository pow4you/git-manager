<script setup lang="ts">
// Element: a branch or tag label on a graph row. Right-click opens the branch menu; a branch can
// be dragged onto another, and a branch or commit dropped on a local one merges, moves or copies.
import { computed } from "vue";
import type { RefLabel } from "@/api";
import type { DropDetail } from "@/drag";
import { startDrag } from "@/drag";
import { t } from "@/i18n";
import { dropOnBranch, openRefMenu } from "@/menus";

const props = defineProps<{ label: RefLabel }>();

const isTag = computed(() => props.label.kind === "tag");
const isLocal = computed(() => props.label.kind === "local" || props.label.kind === "head");
const title = computed(() => (isTag.value ? props.label.name : t("history.graph.refTitle", { name: props.label.name })));

function drag(e: PointerEvent) {
  if (isTag.value) return;
  e.stopPropagation();
  startDrag(e, { tags: ["branch"], id: props.label.name, label: props.label.name });
}

function menu(e: MouseEvent) {
  if (!isTag.value) openRefMenu(props.label, e.clientX, e.clientY);
}
</script>

<template>
  <span
    class="badge"
    :class="label.kind"
    :title="title"
    :data-accept="isLocal ? 'branch commit' : undefined"
    :data-drop-id="label.name"
    :data-hint-branch="t('common.dropBranch', { branch: label.name })"
    :data-hint-commit="t('common.dropCommit', { branch: label.name })"
    @contextmenu.prevent.stop="menu"
    @pointerdown="drag"
    @gm-drop.stop="dropOnBranch(($event as CustomEvent<DropDetail>).detail, label.name)"
    ><span class="name">{{ label.name }}</span></span
  >
</template>

<style scoped>
/* The badge is a flex box; the name inside it is what gets the ellipsis. */
.name {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
}
</style>
