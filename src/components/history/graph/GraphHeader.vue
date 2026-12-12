<script setup lang="ts">
// Box: the graph's column titles; the right-hand columns can be made wider or narrower by
// dragging their left edge, and keep their width.
import { t } from "@/i18n";
import type { GraphColumn } from "@/stores/graphColumns";
import { useGraphColumnsStore } from "@/stores/graphColumns";
import ColumnHandle from "./ColumnHandle.vue";

const right: GraphColumn[] = ["author", "sha", "date"];
const store = useGraphColumnsStore();
const columns: GraphColumn[] = ["author", "sha", "date"];
</script>

<template>
  <div class="header muted">
    <span class="message">{{ t("history.columns.message") }}</span>
    <span v-for="c in columns" :key="c" class="col" :class="c" :style="{ width: `var(--col-${c})` }">
      <ColumnHandle :width="store.current()[c]" @resize="store.resize(c, $event)" />
      {{ t(`history.columns.${c}`) }}
    </span>
  </div>
</template>

<style scoped>
.header {
  display: flex;
  align-items: center;
  gap: 0.5rem;
  height: 1.375rem;
  padding: 0 0.75rem 0 0.5rem;
  border-bottom: 1px solid var(--border);
  font-size: 0.6875rem;
  user-select: none;
}

.message {
  flex: 1;
}

.col {
  position: relative;
  flex: none;
  white-space: nowrap;
}

.date {
  text-align: right;
}
</style>
