<script setup lang="ts">
// Element: what happens to a commit: keep, reword, squash into the previous one, split or drop.
import { t } from "@/i18n";
import { ACTIONS, type ReshapeRow, useReshape } from "./reshape";

defineProps<{ row: ReshapeRow }>();
const r = useReshape();
</script>

<template>
  <select v-model="row.action" :disabled="r.busy">
    <option v-for="a in ACTIONS" :key="a" :value="a">{{ t(`dialogs.reshape.actions.${a}`) }}</option>
  </select>
</template>

<style scoped>
select {
  font: inherit;
  color: inherit;
  background: var(--bg);
  border: 0.0625rem solid var(--border);
  border-radius: var(--radius);
  padding: var(--s2) var(--s5);
  width: 10.5rem;
}
</style>
