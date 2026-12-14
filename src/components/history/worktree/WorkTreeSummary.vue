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
  <p class="muted">
    {{ t("history.workTreeDetail.files", repo.files.length) }}
    <span class="add">+{{ totals.added }}</span> <span class="del">-{{ totals.deleted }}</span
    ><template v-if="staged">{{ t("history.workTreeDetail.staged", { n: staged }) }}</template>
  </p>
</template>

<style scoped>
.add {
  color: var(--ok);
  font-family: var(--mono);
  font-size: var(--fs-sm);
}

.del {
  color: var(--danger);
  font-family: var(--mono);
  font-size: var(--fs-sm);
}
</style>
