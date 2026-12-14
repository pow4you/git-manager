<script setup lang="ts">
// Box: a new branch's name, and Remove while it has no commits.
import { t } from "@/i18n";
import { type Column, useResplit } from "./resplit";

defineProps<{ column: Column }>();
const r = useResplit();
</script>

<template>
  <div class="col-head">
    <input v-model="column.name" class="name mono" spellcheck="false" :disabled="r.busy" :aria-label="t('dialogs.resplit.branchName')" />
    <button v-if="!column.commits.length" class="mini" :title="t('dialogs.resplit.removeColumn')" @click="r.removeColumn(column.id)">
      {{ t("dialogs.resplit.remove") }}
    </button>
  </div>
</template>

<style scoped>
.col-head {
  display: flex;
  gap: var(--s5);
}

.name {
  flex: 1;
  min-width: 0;
  font-size: var(--fs-sm);
  color: inherit;
  background: var(--bg);
  border: 0.0625rem solid var(--border);
  border-radius: var(--radius);
  padding: var(--s3) var(--s5);
  user-select: text;
}

.mini {
  padding: 0 var(--s5);
  font-size: var(--fs-xs);
}
</style>
