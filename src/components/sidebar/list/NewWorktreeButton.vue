<script setup lang="ts">
// Element: "+" in the Worktrees header: a new worktree from the checked-out branch (or commit).
import { computed } from "vue";
import { t } from "@/i18n";
import { useRepoStore } from "@/stores/repo";
import { useWorktreesStore } from "@/stores/worktrees";
import AddButton from "@/components/ui/AddButton.vue";

const repo = useRepoStore();
const worktrees = useWorktreesStore();
const start = computed(() => repo.branchInfo?.head ?? repo.branchInfo?.headHash ?? null);
</script>

<template>
  <AddButton
    :disabled="!start"
    :title="t('sidebar.newWorktree')"
    :label="t('sidebar.newWorktreeLabel')"
    @click="start && worktrees.create(start)"
  />
</template>
