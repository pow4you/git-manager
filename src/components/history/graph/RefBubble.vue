<script setup lang="ts">
// Element: a branch or tag bubble on a graph row (Fork): the lane colour as border, a light tint
// as fill. The checked-out branch has a check and bold text; a remote branch at the same commit is
// a host mark in front; a remote-only branch has the mark inside; a tag is neutral with a tag icon.
// Double-click checks the branch out, right-click opens its menu; a branch can be dragged onto
// another, and a branch or commit dropped on a local one merges, moves or copies. The bubble is a
// flex box; the name inside it is what gets the ellipsis. The row gives the bubble its least and
// largest width.
import { computed } from "vue";
import { cn } from "@/cn";
import { Check, Cloud, Tag } from "@lucide/vue";
import { GithubIcon } from "@/githubIcon";
import type { DropDetail } from "@/drag";
import { startDrag } from "@/drag";
import type { Bubble } from "@/graphRefs";
import { t } from "@/i18n";
import { dropOnBranch, openRefMenu } from "@/menus";
import { useForgeVM } from "@/viewmodels/forge";
import { useBranchesVM } from "@/viewmodels/branches";

const props = defineProps<{ bubble: Bubble; color: string }>();
defineEmits<{ hover: [name: string | null] }>();
const forge = useForgeVM();
const branches = useBranchesVM();

const name = computed(() => props.bubble.label.name);
const isTag = computed(() => props.bubble.kind === "tag");
const isLocal = computed(() => props.bubble.kind === "local" || props.bubble.kind === "head");
const isRemote = computed(() => props.bubble.kind === "remote");
/** The remote's host mark: GitHub when it is the repository's GitHub remote. */
const hostIcon = (remote: string) => (forge.status?.repo?.remote === remote.split("/")[0] ? GithubIcon : Cloud);
const BASE =
  "bubble inline-flex items-center gap-3 min-w-0 text-10 leading-[0.875rem] px-5 border border-[var(--c)] rounded-8 bg-[color-mix(in_srgb,var(--c)_14%,var(--bg))] text-fg whitespace-nowrap";
const KIND: Record<string, string> = {
  head: "head font-bold",
  local: "local",
  remote: "remote bg-bg text-muted",
  tag: "tag border-border bg-bg-subtle text-muted",
};
const bubbleClass = computed(() =>
  cn(BASE, KIND[props.bubble.kind] ?? props.bubble.kind, props.bubble.label.folded && "folded opacity-55 border-dashed"),
);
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
  if (props.bubble.kind === "local") branches.switchTo(name.value);
  else if (isRemote.value) branches.switchTo(name.value.slice(name.value.indexOf("/") + 1));
}
</script>

<template>
  <span class="bubble-wrap inline-flex items-center gap-2">
    <component
      :is="hostIcon(bubble.remote)"
      v-if="bubble.remote"
      class="host flex-none text-muted"
      :size="12"
      :title="t('history.graph.remoteTitle', { remote: bubble.remote })"
    />
    <span
      :class="bubbleClass"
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
      <Check v-if="bubble.kind === 'head'" class="flex-none" :size="11" :aria-label="t('history.graph.checkedOut')" />
      <component :is="hostIcon(name)" v-else-if="isRemote" class="flex-none" :size="11" />
      <Tag v-else-if="isTag" class="flex-none" :size="11" />
      <span class="min-w-0 overflow-hidden text-ellipsis">{{ bubble.text }}</span>
    </span>
  </span>
</template>
