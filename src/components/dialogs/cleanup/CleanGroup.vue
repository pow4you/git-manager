<script setup lang="ts">
// Box: one kind of thing to clean, on one line: picked or not (all, some, none), what it is and why
// it can go, and how many. It unfolds to the single ones, each to pick.
import { ArchiveIcon, CloudIcon, FolderXIcon, GitBranchIcon, HardDriveIcon, HourglassIcon } from "@lucide/vue";
import type { Component } from "vue";
import { computed, ref } from "vue";
import { t } from "@/i18n";
import Button from "@/components/ui/Button.vue";
import FoldChevron from "@/components/ui/tree/FoldChevron.vue";
import type { Group, GroupId } from "./cleanup";
import { useCleanup } from "./cleanup";

const props = defineProps<{ group: Group }>();
const c = useCleanup();
const ICONS: Record<GroupId, Component> = {
  local: GitBranchIcon,
  remote: CloudIcon,
  stale: HourglassIcon,
  worktrees: FolderXIcon,
  stashes: ArchiveIcon,
  storage: HardDriveIcon,
};

const open = ref(false);
const title = computed(() => t(`dialogs.cleanup.group.${props.group.id}.title`));
const hint = computed(() => t(`dialogs.cleanup.group.${props.group.id}.hint`, { base: c.mergedInto ?? t("dialogs.cleanup.defaultBranch"), days: c.staleDays }));
const picked = computed(() => c.picked(props.group).length);
const all = computed(() => picked.value === props.group.items.length);
const count = computed(() => (picked.value && !all.value ? `${picked.value} / ${props.group.items.length}` : `${props.group.items.length}`));
</script>

<template>
  <li class="[&+&]:border-t border-border">
    <div class="flex items-center gap-8 py-8 px-13 hover:bg-bg-hover" @click="c.toggleGroup(group)">
      <input
        type="checkbox"
        class="flex-none"
        :checked="all"
        :indeterminate.prop="picked > 0 && !all"
        :disabled="c.busy"
        :aria-label="t('dialogs.cleanup.pick', { what: title })"
        @click.stop="c.toggleGroup(group)"
      />
      <component :is="ICONS[group.id]" :size="16" class="flex-none text-muted" aria-hidden="true" />
      <span class="flex-1 min-w-0">
        <span class="block font-semibold truncate">{{ title }}</span>
        <span class="block text-12 text-muted truncate" :title="hint">{{ hint }}</span>
      </span>
      <Button
        v-if="group.id !== 'storage'"
        variant="quiet"
        type="button"
        class="flex-none gap-3 px-5 tabular-nums text-muted"
        :aria-expanded="open"
        :aria-label="t('dialogs.cleanup.show', { what: title })"
        @click.stop="open = !open"
      >
        {{ count }}<FoldChevron :open="open" />
      </Button>
    </div>
    <ul v-if="open" class="list-none m-0 pt-0 px-0 pb-8 max-h-[13rem] overflow-auto">
      <li
        v-for="i in group.items"
        :key="i.key"
        class="flex items-center gap-8 py-3 pr-13 pl-34 text-12"
        :class="!group.whole && 'hover:bg-bg-hover'"
        @click="!group.whole && c.toggle(i.key)"
      >
        <input v-if="!group.whole" type="checkbox" class="flex-none" :checked="c.isSelected(i.key)" :disabled="c.busy" :aria-label="i.name" @click.stop="c.toggle(i.key)" />
        <span class="flex-1 min-w-0 truncate" :title="i.name">{{ i.name }}</span>
        <span class="flex-none max-w-[50%] truncate text-muted" :title="i.detail">{{ i.detail }}</span>
      </li>
    </ul>
  </li>
</template>
