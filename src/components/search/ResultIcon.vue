<script setup lang="ts">
// Element: the icon of a search result's kind; a file gets its file-type icon.
import {
  ArchiveIcon,
  FolderGit2Icon,
  GitBranchIcon,
  GitCommitHorizontalIcon,
  SettingsIcon,
  TagIcon,
  ZapIcon,
} from "lucide-vue-next";
import type { Result } from "@/stores/search";
import FileIcon from "@/components/files/row/FileIcon.vue";

defineProps<{ result: Result }>();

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
  <span class="icon">
    <FileIcon v-if="result.kind === 'file'" :path="result.label" />
    <component :is="ICONS[result.kind]" v-else :size="14" aria-hidden="true" />
  </span>
</template>

<style scoped>
.icon {
  display: inline-flex;
  flex: none;
  align-items: center;
  justify-content: center;
  width: 1rem;
  color: var(--text-muted);
}
</style>
