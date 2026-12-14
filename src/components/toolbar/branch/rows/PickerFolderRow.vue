<script setup lang="ts">
// Element: a folder of branches (`feat` for `feat/search`): a click folds it.
import FoldChevron from "@/components/ui/FoldChevron.vue";
import PickerRow from "./PickerRow.vue";

defineProps<{ label: string; path: string; count: number; depth: number; open: boolean; active: boolean }>();
</script>

<template>
  <PickerRow :depth="depth" :active="active" :title="path" :aria-expanded="open">
    <FoldChevron :open="open" />
    <span class="label">{{ label }}</span>
    <span class="count">{{ count }}</span>
  </PickerRow>
</template>

<style scoped>
.label {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.count {
  font-size: var(--fs-xs);
  color: var(--text-muted);
}
</style>
