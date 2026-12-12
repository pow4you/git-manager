<script setup lang="ts">
// Box: a step's line: handle, what happens to the commit, its hash, subject and age, and
// Move up and down.
import { relativeTime } from "@/api";
import { t } from "@/i18n";
import ActionSelect from "./ActionSelect.vue";
import MoveButtons from "./MoveButtons.vue";
import type { ReshapeRow } from "./reshape";

defineProps<{ row: ReshapeRow; index: number }>();
</script>

<template>
  <div class="row">
    <span class="handle muted" :title="t('dialogs.reshape.dragTitle')">::</span>
    <ActionSelect :row="row" />
    <span class="mono muted">{{ row.hash.slice(0, 7) }}</span>
    <span class="subject" :class="{ dropped: row.action === 'drop' }" :title="row.message">{{ row.subject }}</span>
    <span class="muted when">{{ relativeTime(row.time) }}</span>
    <MoveButtons :index="index" />
  </div>
</template>

<style scoped>
.row {
  display: flex;
  align-items: center;
  gap: 0.5rem;
}

.handle {
  cursor: grab;
  font-family: var(--mono);
  user-select: none;
}

.subject {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.dropped {
  text-decoration: line-through;
  color: var(--text-muted);
}

.when {
  font-size: 0.75rem;
  white-space: nowrap;
}
</style>
