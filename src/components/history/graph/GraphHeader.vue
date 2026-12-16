<script setup lang="ts">
// Box: the graph's column titles; the right-hand columns can be made wider or narrower by
// dragging their left edge, and keep their width. A title runs from its line to the next one and
// the message keeps the same least width, like the cells of a row, so the titles stay over their
// columns however narrow the pane.
import { t } from "@/i18n";
import type { GraphColumn } from "@/stores/graphColumns";
import { useGraphColumnsStore } from "@/stores/graphColumns";
import ColumnHandle from "./ColumnHandle.vue";

const store = useGraphColumnsStore();
const columns: GraphColumn[] = ["author", "sha", "date"];
</script>

<template>
  <div
    class="header flex items-center h-[1.375rem] pl-8 pr-[calc(var(--s13)+var(--scrollbar,0px))] border-b border-border text-10 text-muted select-none"
  >
    <span class="flex-1 min-w-[var(--min-message)] pr-8 overflow-hidden">{{ t("history.columns.message") }}</span>
    <span
      v-for="c in columns"
      :key="c"
      class="col relative flex-none px-8 truncate"
      :class="[c, c === 'date' && 'pr-0 text-right']"
      :style="{ width: `var(--col-${c})` }">
      <ColumnHandle :width="store.current()[c]" @resize="store.resize(c, $event)" />
      {{ t(`history.columns.${c}`) }}
    </span>
  </div>
</template>
