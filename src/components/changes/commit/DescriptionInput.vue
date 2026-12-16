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

  flex: 1;
  field-sizing: content;
  min-height: 5lh;
  max-height: 9lh;
  overflow-y: auto;

  background: var(--bg);
  border: 0.0625rem solid var(--border);
  border-radius: var(--radius);
  padding: var(--s5) var(--s8);
  resize: vertical;
  user-select: text;
}
</style>
