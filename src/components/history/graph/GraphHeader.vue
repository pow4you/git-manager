<script setup lang="ts">
// Box: the graph's column titles; the right-hand columns can be made wider or narrower by
// dragging their left edge, and keep their width. A title runs from its line to the next one and
// the message keeps the same least width, like the cells of a row, so the titles stay over their
// columns however narrow the pane. Next to "Message", the switch for "Only this branch".
import { FocusIcon } from "@lucide/vue";
import { t } from "@/i18n";
import { openGraphMenu } from "@/menus";
import type { GraphColumn } from "@/stores/graphColumns";
import IconButton from "@/components/ui/IconButton.vue";
import ColumnHandle from "./ColumnHandle.vue";
import { useHistoryVM } from "@/viewmodels/history";

const store = useHistoryVM().columns;
const scope = useHistoryVM().scope;
defineProps<{ columns: GraphColumn[]; scale: number }>();
</script>

<template>
  <div
    class="header flex items-center h-[1.375rem] pl-8 pr-[calc(var(--s13)+var(--scrollbar,0px))] border-b border-border text-10 text-muted select-none"
    @contextmenu.prevent.stop="openGraphMenu($event.clientX, $event.clientY)"
  >
    <span class="flex flex-1 items-center gap-5 min-w-[var(--min-message)] pr-8 overflow-hidden">
      {{ t("history.columns.message") }}
      <IconButton
        class="only-toggle flex-none size-pill"
        :class="scope.only && 'text-accent'"
        :title="t(scope.only ? 'history.scope.all' : 'history.scope.onlyButton')"
        :aria-pressed="scope.only"
        @click="scope.setOnly(!scope.only)"
      >
        <FocusIcon :size="12" aria-hidden="true" />
      </IconButton>
    </span>
    <span
      v-for="c in columns"
      :key="c"
      class="col relative flex-none px-8 truncate"
      :class="[c, c === 'date' && 'pr-0 text-right']"
      :style="{ width: `var(--col-${c})` }">
      <ColumnHandle :width="store.current()[c] * scale" @resize="store.resize(c, $event / scale)" />
      {{ t(`history.columns.${c}`) }}
    </span>
  </div>
</template>
