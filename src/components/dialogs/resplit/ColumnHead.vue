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
  gap: 0.25rem;
}

.name {
  flex: 1;
  min-width: 0;
  font-size: 0.75rem;
  color: inherit;
  background: var(--bg);
  border: 0.0625rem solid var(--border);
  border-radius: var(--radius);
  padding: 0.1875rem 0.375rem;
  user-select: text;
}

.mini {
  padding: 0 0.375rem;
  font-size: 0.6875rem;
}
</style>
