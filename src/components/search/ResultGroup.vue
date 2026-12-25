<script setup lang="ts">
// Box: one kind of search result: a header, its results, and "N more" when some are hidden.
// A result is its kind's icon (a file gets its file-type icon), the label with the matched letters
// bold (a folder muted), and a muted detail on the right. Clicking "N more" leaves the cursor in
// the search field.
import {
  ArchiveIcon,
  FolderGit2Icon,
  GitBranchIcon,
  GitCommitHorizontalIcon,
  SettingsIcon,
  TagIcon,
  ZapIcon,
} from "@lucide/vue";
import type { MessageKey } from "@/i18n";
import { t } from "@/i18n";
import type { Result, ResultGroup, ResultKind } from "@/stores/search";
import FileIcon from "@/components/files/row/FileIcon.vue";
import Button from "@/components/ui/Button.vue";
import MatchText from "@/components/ui/MatchText.vue";

defineProps<{ group: ResultGroup; active: string | null }>();
const emit = defineEmits<{ pick: [result: Result, el: HTMLElement]; hover: [key: string]; more: [] }>();

const TITLES: Record<ResultKind, MessageKey> = {
  recent: "search.groups.recent",
  action: "search.groups.action",
  branch: "search.groups.branch",
  tag: "search.groups.tag",
  stash: "search.groups.stash",
  commit: "search.groups.commit",
  file: "search.groups.file",
  repo: "search.groups.repo",
  setting: "search.groups.setting",
};
const ICONS = {
  action: ZapIcon,
  branch: GitBranchIcon,
  tag: TagIcon,
  stash: ArchiveIcon,
  commit: GitCommitHorizontalIcon,
  repo: FolderGit2Icon,
  setting: SettingsIcon,
} as const;
</script>

<template>
  <section class="[&+&]:mt-5">
    <h4 class="mt-5 mx-8 mb-2 text-10 font-semibold uppercase tracking-[0.04em] text-muted">{{ group.title ?? t(TITLES[group.kind]) }}</h4>
    <div
      v-for="r in group.results"
      :key="r.result.key"
      class="flex items-center gap-8 min-h-[1.75rem] py-2 px-8 rounded-[0.25rem] cursor-default"
      :class="{ 'bg-bg-hover': active === `${group.kind}|${r.result.key}`, 'text-muted': !!r.result.disabled }"
      role="option"
      :aria-selected="active === `${group.kind}|${r.result.key}`"
      :title="typeof r.result.disabled === 'string' ? r.result.disabled : undefined"
      @click="emit('pick', r.result, $event.currentTarget as HTMLElement)"
      @mousemove="emit('hover', `${group.kind}|${r.result.key}`)"
    >
      <span class="inline-flex flex-none items-center justify-center w-pill text-muted">
        <FileIcon v-if="r.result.kind === 'file'" :path="r.result.label" />
        <component :is="r.result.icon ?? ICONS[r.result.kind]" v-else :size="14" aria-hidden="true" />
      </span>
      <MatchText :text="r.result.label" :positions="r.positions" :dim="r.result.dim" />
      <span
        v-if="r.result.detail"
        class="detail flex-[0_1_auto] ml-auto pl-13 max-w-[50%] truncate text-10 text-muted"
        >{{ r.result.detail }}</span
      >
    </div>
    <Button
      v-if="group.more"
      variant="link"
      class="mt-0 mr-0 mb-2 ml-34 py-2 px-5 border border-transparent text-12 hover:underline"
      @mousedown.prevent
      @click="emit('more')"
    >
      {{ t("search.more", group.more) }}
    </Button>
  </section>
</template>
