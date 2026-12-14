<script setup lang="ts">
// Box: the graph's column titles; the right-hand columns can be made wider or narrower by
// dragging their left edge, and keep their width.
import { t } from "@/i18n";
import type { GraphColumn } from "@/stores/graphColumns";
import { useGraphColumnsStore } from "@/stores/graphColumns";
import ColumnHandle from "./ColumnHandle.vue";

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
  height: 1.375rem;
  padding: 0 calc(var(--s13) + var(--scrollbar, 0px)) 0 var(--s8);
  border-bottom: 1px solid var(--border);
  font-size: var(--fs-xs);
  user-select: none;
}

/* The same least width as a row's message, so the titles stay over their columns however narrow. */
.message {
  flex: 1;
  min-width: var(--min-message);
  padding-right: var(--s8);
  overflow: hidden;
}

/* A column runs from its line to the next one, like its cells in the rows (same padding). */
.col {
  position: relative;
  flex: none;
  padding: 0 var(--s8);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.date {
  padding-right: 0;
  text-align: right;
}
</style>
