<script setup lang="ts">
// Element: the first line of the commit message.
import { t } from "@/i18n";
import { useChangesStore } from "@/stores/changes";

const changes = useChangesStore();
</script>

<template>
  <input v-model="changes.summary" class="summary" :placeholder="t('changes.summary')" :disabled="changes.busy" />
</template>

<style scoped>
.summary {
  font: inherit;
  font-weight: 600;
  color: inherit;
  background: var(--bg);
  border: 0.0625rem solid var(--border);
  border-radius: var(--radius);
  padding: 0.3125rem 0.5rem;
  user-select: text;
}
</style>
