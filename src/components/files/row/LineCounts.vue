<script setup lang="ts">
// Element: lines added and removed (+ after the number when it was capped), or "binary".
import type { LineCount } from "@/api";
import { t } from "@/i18n";

defineProps<{ lines: LineCount | null }>();
</script>

<template>
  <span class="flex-none flex gap-5 font-mono text-10 tabular-nums">
    <template v-if="lines?.binary"><span class="text-muted">{{ t("files.binary") }}</span></template>
    <template v-else-if="lines">
      <span class="text-ok">+{{ lines.added }}{{ lines.capped ? "+" : "" }}</span>
      <span class="text-danger">-{{ lines.deleted }}</span>
    </template>
  </span>
</template>
