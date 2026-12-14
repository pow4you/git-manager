<script setup lang="ts">
// Element: in the Worktrees header while a worktree's folder is gone: forgets those worktrees.
import { computed } from "vue";
import { t } from "@/i18n";
import { useWorktreesStore } from "@/stores/worktrees";

const worktrees = useWorktreesStore();
const missing = computed(() => worktrees.list.filter((w) => w.missing).length);
</script>

<template>
  <button v-if="missing" class="quiet prune" :title="t('sidebar.pruneTitle')" @click="worktrees.prune()">
    {{ t("sidebar.prune", { n: missing }, missing) }}
  </button>
</template>

<style scoped>
/* The app's .quiet button, sized for a section header. */
.prune {
  flex: none;
  padding: 0 var(--s5);
  font-size: var(--fs-xs);
  line-height: var(--h-pill);
}
</style>
