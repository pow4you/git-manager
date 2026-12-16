<script setup lang="ts">
// Element: commits not yet pushed (ahead) or not yet pulled (behind).
import { t } from "@/i18n";

defineProps<{ direction: "ahead" | "behind"; count: number }>();
</script>

<template>
  <span class="count" :title="t(direction === 'ahead' ? 'sidebar.ahead' : 'sidebar.behind')"
    ><template v-if="direction === 'ahead'">&uarr;</template><template v-else>&darr;</template>{{ count }}</span
  >
</template>

<style scoped>
.count {
  font-size: var(--fs-xs);
  color: var(--text-muted);
  font-variant-numeric: tabular-nums;
}
</style>
