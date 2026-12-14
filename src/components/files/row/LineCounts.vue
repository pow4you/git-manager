<script setup lang="ts">
// Element: lines added and removed (+ after the number when it was capped), or "binary".
import type { LineCount } from "@/api";
import { t } from "@/i18n";

defineProps<{ lines: LineCount | null }>();
</script>

<template>
  <span class="count">
    <template v-if="lines?.binary"><span class="muted">{{ t("files.binary") }}</span></template>
    <template v-else-if="lines">
      <span class="add">+{{ lines.added }}{{ lines.capped ? "+" : "" }}</span>
      <span class="del">-{{ lines.deleted }}</span>
    </template>
  </span>
</template>

<style scoped>
.count {
  flex: none;
  display: flex;
  gap: var(--s5);
  font-family: var(--mono);
  font-size: var(--fs-xs);
  font-variant-numeric: tabular-nums;
}

.add {
  color: var(--ok);
}

.del {
  color: var(--danger);
}
</style>
