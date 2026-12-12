<script setup lang="ts">
// Element: the new message of a reworded commit, or of a commit others are squashed into.
import { t } from "@/i18n";
import { type ReshapeRow, useReshape } from "./reshape";

defineProps<{ row: ReshapeRow }>();
const r = useReshape();
</script>

<template>
  <textarea
    v-model="row.draft"
    class="message"
    rows="3"
    :disabled="r.busy"
    :placeholder="row.action === 'reword' ? t('dialogs.reshape.newMessage') : t('dialogs.reshape.combinedMessage')"
    @input="row.touched = true"
  />
</template>

<style scoped>
.message {
  width: calc(100% - 2.25rem);
  margin: 0.375rem 0 0.125rem 2.25rem;
  font: inherit;
  color: inherit;
  background: var(--bg);
  border: 0.0625rem solid var(--border);
  border-radius: var(--radius);
  padding: 0.3125rem 0.5rem;
  resize: vertical;
  user-select: text;
}
</style>
