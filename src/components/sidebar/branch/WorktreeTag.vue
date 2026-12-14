<script setup lang="ts">
// Element: on a local branch checked out in another worktree: a folder mark naming that worktree
// in its tooltip. Double-click opens it; git will not check the branch out here as well.
import { computed } from "vue";
import { FolderGit2Icon } from "lucide-vue-next";
import type { Branch } from "@/api";
import { t } from "@/i18n";
import { useWorktreesStore } from "@/stores/worktrees";

const props = defineProps<{ branch: Branch }>();
const worktrees = useWorktreesStore();
const w = computed(() => (props.branch.kind === "local" ? worktrees.byBranch.get(props.branch.branch) : undefined));
</script>

<template>
  <span
    v-if="w"
    class="worktree-tag"
    :title="t('sidebar.worktree.branchElsewhere', { branch: branch.branch, path: w.path })"
    @dblclick.stop="worktrees.open(w)"
  >
    <FolderGit2Icon :size="12" aria-hidden="true" />
  </span>
</template>

<style scoped>
.worktree-tag {
  flex: none;
  display: inline-flex;
  align-items: center;
  color: var(--accent);
}
</style>
