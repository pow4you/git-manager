<script setup lang="ts">
// Element: a branch or tag bubble on a graph row (Fork): the lane colour as border, a light tint
// as fill. The checked-out branch has a check and bold text; a remote branch at the same commit is
// a host mark in front; a remote-only branch has the mark inside; a tag is neutral with a tag icon.
// Double-click checks the branch out, right-click opens its menu; a branch can be dragged onto
// another, and a branch or commit dropped on a local one merges, moves or copies.
import { computed } from "vue";
import { Check, Cloud, Github, Tag } from "lucide-vue-next";
import type { DropDetail } from "@/drag";
import { startDrag } from "@/drag";
import type { Bubble } from "@/graphRefs";
import { t } from "@/i18n";
import { dropOnBranch, openRefMenu } from "@/menus";
import { useGithubStore } from "@/stores/github";
import { useOperationsStore } from "@/stores/operations";

const props = defineProps<{ bubble: Bubble; color: string }>();
defineEmits<{ hover: [name: string | null] }>();
const github = useGithubStore();
const ops = useOperationsStore();

const name = computed(() => props.bubble.label.name);
const isTag = computed(() => props.bubble.kind === "tag");
const isLocal = computed(() => props.bubble.kind === "local" || props.bubble.kind === "head");
const isRemote = computed(() => props.bubble.kind === "remote");
/** The remote's host mark: GitHub when it is the repository's GitHub remote. */
const hostIcon = (remote: string) => (github.status?.repo?.remote === remote.split("/")[0] ? Github : Cloud);
const title = computed(() => {
  if (props.bubble.label.folded) return t("history.graph.foldedRef", { name: name.value });
  if (isTag.value) return name.value;
  if (isRemote.value) return t("history.graph.remoteOnlyTitle", { name: name.value });
  return t("history.graph.refTitle", { name: name.value });
});

function drag(e: PointerEvent) {
  if (isTag.value) return;
  e.stopPropagation();
  startDrag(e, { tags: ["branch"], id: name.value, label: name.value });
}

function menu(e: MouseEvent) {
  if (!isTag.value) openRefMenu(props.bubble.label, e.clientX, e.clientY);
}

function checkout() {
  if (props.bubble.kind === "local") ops.switchTo(name.value);
  else if (isRemote.value) ops.switchTo(name.value.slice(name.value.indexOf("/") + 1));
}
</script>

<template>
  <span class="bubble-wrap">
    <component
      :is="hostIcon(bubble.remote)"
      v-if="bubble.remote"
      class="host"
      :size="12"
      :title="t('history.graph.remoteTitle', { remote: bubble.remote })"
    />
    <span
      class="bubble"
      :class="[bubble.kind, { folded: bubble.label.folded }]"
      :style="{ '--c': color }"
      :title="title"
      :data-accept="isLocal ? 'branch commit' : undefined"
      :data-drop-id="name"
      :data-hint-branch="t('common.dropBranch', { branch: name })"
      :data-hint-commit="t('common.dropCommit', { branch: name })"
      @contextmenu.prevent.stop="menu"
      @pointerdown="drag"
      @dblclick.stop="checkout"
      @mouseenter="$emit('hover', isTag ? null : name)"
      @mouseleave="$emit('hover', null)"
      @gm-drop.stop="dropOnBranch(($event as CustomEvent<DropDetail>).detail, name)"
    >
      <Check v-if="bubble.kind === 'head'" class="icon" :size="11" :aria-label="t('history.graph.checkedOut')" />
      <component :is="hostIcon(name)" v-else-if="isRemote" class="icon" :size="11" />
      <Tag v-else-if="isTag" class="icon" :size="11" />
      <span class="name">{{ bubble.text }}</span>
    </span>
  </span>
</template>

<style scoped>
.bubble-wrap {
  display: inline-flex;
  align-items: center;
  gap: var(--s2);
  min-width: 0;
}

.host {
  flex: none;
  color: var(--text-muted);
}

.bubble {
  display: inline-flex;
  align-items: center;
  gap: var(--s3);
  min-width: 0;
  font-size: var(--fs-xs);
  line-height: 0.875rem;
  padding: 0 var(--s5);
  border: 1px solid var(--c);
  border-radius: 0.5rem;
  background: color-mix(in srgb, var(--c) 14%, var(--bg));
  color: var(--text);
  white-space: nowrap;
}

.bubble.head {
  font-weight: 700;
}

.bubble.remote {
  background: var(--bg);
  color: var(--text-muted);
}

.bubble.tag {
  border-color: var(--border);
  background: var(--bg-subtle);
  color: var(--text-muted);
}

.icon {
  flex: none;
}

.bubble.folded {
  opacity: 0.55;
  border-style: dashed;
}

/* The bubble is a flex box; the name inside it is what gets the ellipsis. */
.name {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
}
</style>
