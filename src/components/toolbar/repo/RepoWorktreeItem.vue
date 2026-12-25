<script setup lang="ts">
// Box: a worktree of a repository in the picker, indented under it: its folder and the branch it
// has checked out. A click opens it in this window.
import { FolderGit2Icon } from "@lucide/vue";
import { t } from "@/i18n";
import { openPickerWorktreeMenu } from "@/menus";
import type { WorktreeEntry } from "@/repoFind";
import { useRepositoriesVM } from "@/viewmodels/repositories";
import MatchText from "@/components/ui/MatchText.vue";

defineProps<{ entry: WorktreeEntry; active: boolean }>();
const repos = useRepositoriesVM();
</script>

<template>
  <div
    class="flex items-center gap-5 py-3 pl-34 pr-5 rounded-[0.25rem] cursor-default hover:bg-bg-hover"
    :class="active && 'bg-bg-hover'"
    role="option"
    :aria-selected="active"
    :title="entry.worktree.path"
    @click="repos.picker.pickWorktree(entry.worktree)"
    @contextmenu.prevent.stop="openPickerWorktreeMenu(entry.worktree, $event.clientX, $event.clientY)"
  >
    <FolderGit2Icon class="flex-none text-muted" :size="12" aria-hidden="true" />
    <MatchText :class="repos.isCurrent(entry.worktree) && 'font-semibold'" :text="entry.worktree.name" :positions="entry.positions" />
    <span class="min-w-0 truncate ml-auto pl-8 text-10 text-muted">{{ entry.worktree.branch ?? t("sidebar.worktree.detached") }}</span>
  </div>
</template>
