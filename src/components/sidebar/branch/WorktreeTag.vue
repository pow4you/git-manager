<script setup lang="ts">
// Element: on a local branch checked out in another worktree: a folder mark naming that worktree
// in its tooltip. Double-click opens it; git will not check the branch out here as well.
import { computed } from "vue";
import { FolderGit2Icon } from "@lucide/vue";
import type { Branch } from "@/api";
import { t } from "@/i18n";
import { useWorktreesVM } from "@/viewmodels/worktrees";

const props = defineProps<{ branch: Branch }>();
const worktrees = useWorktreesVM();
const w = computed(() => worktrees.elsewhere(props.branch));
</script>

<template>
  <span
    v-if="w"
    class="inline-flex shrink-0 items-center text-accent"
    :title="t('sidebar.worktree.branchElsewhere', { branch: branch.branch, path: w.path })"
    @dblclick.stop="worktrees.open(w)"
  >
    <FolderGit2Icon :size="12" aria-hidden="true" />
  </span>
</template>
