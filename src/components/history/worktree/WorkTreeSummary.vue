<script setup lang="ts">
// Element: how many files changed, lines added and deleted, and how many are staged.
import { computed } from "vue";
import { t } from "@/i18n";
import { useSyncVM } from "@/viewmodels/sync";


const sync = useSyncVM();

const totals = computed(() => {
  let added = 0;
  let deleted = 0;
  for (const f of sync.files) {
    if (!f.lines || f.lines.binary) continue;
    added += f.lines.added;
    deleted += f.lines.deleted;
  }
  return { added, deleted };
});
const staged = computed(() => sync.files.filter((f) => f.staged !== "none").length);
</script>

<template>
  <p class="text-muted">
    {{ t("history.workTreeDetail.files", sync.files.length) }}
    <span class="font-mono text-12 text-ok">+{{ totals.added }}</span> <span class="font-mono text-12 text-danger">-{{ totals.deleted }}</span
    ><template v-if="staged">{{ t("history.workTreeDetail.staged", { n: staged }) }}</template>
  </p>
</template>
