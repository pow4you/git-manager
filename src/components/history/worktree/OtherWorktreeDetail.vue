<script setup lang="ts">
// Box: the right-hand pane when another worktree's row is selected in the graph: its folder and
// branch, a button that opens it in this window, and its uncommitted files as git lists them.
import { FolderGit2Icon } from "@lucide/vue";
import { ref, watch } from "vue";
import type { WorktreeRow } from "@/gateway/history";
import { t } from "@/i18n";
import { useWorktreesVM } from "@/viewmodels/worktrees";
import Button from "@/components/ui/Button.vue";
import Skeleton from "@/components/ui/Skeleton.vue";

const props = defineProps<{ worktree: WorktreeRow }>();
const worktrees = useWorktreesVM();

const lines = ref<string[] | null>(null);
watch(
  () => props.worktree,
  async (w, _, onCleanup) => {
    let mine = true;
    onCleanup(() => (mine = false));
    lines.value = null;
    const found = await worktrees.changesOf(w.path);
    if (mine) lines.value = found;
  },
  { immediate: true },
);
</script>

<template>
  <aside class="detail flex flex-col min-h-0 min-w-0 border-l border-border">
    <header class="pt-13 px-13 pb-8 border-b border-border">
      <h2 class="mt-0 mx-0 mb-5 text-16 font-semibold break-words">{{ worktree.name }}</h2>
      <p class="mt-0 mx-0 mb-3 text-muted">
        {{ worktree.branch ? t("sidebar.worktree.onBranch", { branch: worktree.branch }) : t("sidebar.worktree.detached") }}
      </p>
      <p class="mt-0 mx-0 mb-8 text-12 text-muted break-all select-text">{{ worktree.path }}</p>
      <Button variant="primary" @click="worktrees.open(worktree)"><FolderGit2Icon :size="14" aria-hidden="true" />{{ t("menus.worktree.open") }}</Button>
    </header>
    <div class="pt-8 px-13 pb-5 text-12 text-muted">{{ t("sidebar.worktree.changesTitle", { n: worktree.changes }, worktree.changes) }}</div>
    <Skeleton v-if="!lines" class="px-13" :label="t('diff.loading')" :n="Math.min(worktree.changes, 8)" />
    <ul v-else class="flex-1 min-h-0 m-0 px-13 pb-8 overflow-auto list-none font-mono text-12 select-text">
      <li v-for="line in lines" :key="line" class="whitespace-pre">{{ line }}</li>
    </ul>
  </aside>
</template>
