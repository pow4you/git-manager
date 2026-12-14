<script setup lang="ts">
// Box: Add branch, Suggest branches, One branch per commit.
import { t } from "@/i18n";
import { useResplit } from "./resplit";

const r = useResplit();
</script>

<template>
  <div class="side">
    <button class="add" :disabled="r.busy" @click="r.addColumn">{{ t("dialogs.resplit.add") }}</button>
    <button class="add" :disabled="r.busy || r.suggesting" :title="t('dialogs.resplit.suggestTitle')" @click="r.suggestBranches">
      {{ r.suggesting ? t("dialogs.resplit.suggesting") : t("dialogs.resplit.suggest") }}
    </button>
    <button class="add" :disabled="r.busy" :title="t('dialogs.resplit.onePerCommitTitle')" @click="r.onePerCommit">
      {{ t("dialogs.resplit.onePerCommit") }}
    </button>
  </div>
</template>

<style scoped>
.side {
  flex: 0 0 auto;
  display: flex;
  flex-direction: column;
  gap: var(--s5);
  align-items: stretch;
}
</style>
