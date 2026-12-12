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
  gap: 0.3125rem;
  font-family: var(--mono);
  font-size: 0.6875rem;
  font-variant-numeric: tabular-nums;
}

.add {
  color: var(--ok);
}

.del {
  color: var(--danger);
}
</style>
