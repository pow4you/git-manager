<script setup lang="ts">
// Element: the rest of the commit message.
import { t } from "@/i18n";
import { useChangesStore } from "@/stores/changes";

const changes = useChangesStore();
</script>

<template>
  <textarea v-model="changes.description" :placeholder="t('changes.description')" rows="4" :disabled="changes.busy" />
</template>

<style scoped>
textarea {
  font: inherit;
  color: inherit;

  field-sizing: content;
  min-height: 5lh;
  max-height: 11lh;
  overflow-y: auto;

  background: var(--bg);
  border: 0.0625rem solid var(--border);
  border-radius: var(--radius);
  padding: 0.3125rem 0.5rem;
  resize: vertical;
  user-select: text;
}
</style>
