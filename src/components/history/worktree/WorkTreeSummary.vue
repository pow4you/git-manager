<script setup lang="ts">
// Element: how many files changed, lines added and deleted, and how many are staged.
import { computed } from "vue";
import { t } from "@/i18n";
import { useRepoStore } from "@/stores/repo";

const repo = useRepoStore();

const totals = computed(() => {
  let added = 0;
  let deleted = 0;
  for (const f of repo.files) {
    if (!f.lines || f.lines.binary) continue;
    added += f.lines.added;
    deleted += f.lines.deleted;
  }
  return { added, deleted };
});
const staged = computed(() => repo.files.filter((f) => f.staged !== "none").length);
</script>

<template>
  <p class="text-muted">
    {{ t("history.workTreeDetail.files", repo.files.length) }}
    <span class="font-mono text-12 text-ok">+{{ totals.added }}</span> <span class="font-mono text-12 text-danger">-{{ totals.deleted }}</span
    ><template v-if="staged">{{ t("history.workTreeDetail.staged", { n: staged }) }}</template>
  </p>
</template>
