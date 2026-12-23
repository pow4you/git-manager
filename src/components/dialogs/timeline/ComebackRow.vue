<script setup lang="ts">
// Element: something that can come back: what it is, its message, when, and the button for it.
import { ArchiveIcon, ArchiveRestoreIcon, CloudIcon, GitBranchIcon, GitCommitHorizontalIcon } from "@lucide/vue";
import type { Component } from "vue";
import { computed } from "vue";
import { formatDate, relativeTime } from "@/format";
import { t } from "@/i18n";
import type { Comeback } from "@/timeline";
import Button from "@/components/ui/Button.vue";
import { useTimeline } from "./timeline";

const props = defineProps<{ item: Comeback }>();
const d = useTimeline();
const ICONS: Record<Comeback["kind"], Component> = {
  branch: GitBranchIcon,
  remote: CloudIcon,
  stash: ArchiveIcon,
  detached: GitCommitHorizontalIcon,
  commit: GitCommitHorizontalIcon,
};
const makesBranch = computed(() => props.item.kind === "commit" || props.item.kind === "detached");
</script>

<template>
  <li class="flex items-center gap-8 min-h-row px-8 [li+&]:border-t border-border">
    <component :is="ICONS[item.kind]" :size="14" aria-hidden="true" class="flex-none text-muted" />
    <span class="flex-none w-[8rem] text-12 text-muted truncate">{{ t(`dialogs.timeline.what.${item.kind}`) }}</span>
    <span class="min-w-0 truncate font-semibold" :title="item.name">{{ item.name }}</span>
    <span class="flex-1 min-w-0 truncate text-muted" :title="item.detail">{{ item.detail }}</span>
    <span class="flex-none text-12 text-muted" :title="formatDate(item.time)">{{ relativeTime(item.time) }}</span>
    <Button variant="quiet" type="button" class="flex-none py-2 px-5 text-12" :disabled="!!d.blocked" :title="d.blocked" @click="d.bringBack(item)">
      <component :is="makesBranch ? GitBranchIcon : ArchiveRestoreIcon" :size="12" aria-hidden="true" />
      {{ t(makesBranch ? "sidebar.archive.makeBranch" : "dialogs.timeline.restore") }}
    </Button>
  </li>
</template>
