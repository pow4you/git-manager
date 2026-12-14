<script setup lang="ts">
// Element: one deleted (or failed) branch, what git said, and Restore.
import { t } from "@/i18n";
import { type CleanupOutcome, targetLabel, useCleanup } from "./cleanup";

defineProps<{ outcome: CleanupOutcome }>();
const c = useCleanup();
</script>

<template>
  <li :class="{ failed: !outcome.ok }">
    <span class="name">{{ targetLabel(outcome.target) }}</span>
    <span class="msg" :class="outcome.ok ? 'muted' : 'error'">{{ outcome.restored ?? outcome.restoreError ?? outcome.message }}</span>
    <button v-if="outcome.ok && !outcome.restored" :disabled="c.busy" @click="c.restore(outcome)">
      {{ t("dialogs.cleanup.restore") }}
    </button>
  </li>
</template>

<style scoped>
.name {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.msg {
  font-size: var(--fs-sm);
  max-width: 55%;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.error {
  color: var(--danger);
  white-space: pre-wrap;
}
</style>
