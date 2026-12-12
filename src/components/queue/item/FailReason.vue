<script setup lang="ts">
// Element: why the item failed.
import type { QueueItem } from "@/api";

defineProps<{ item: QueueItem }>();
</script>

<template>
  <div class="reason">{{ item.message }}</div>
</template>

<style scoped>
.reason {
  margin-top: 0.125rem;
  font-size: 0.75rem;
  color: var(--danger);
  white-space: pre-wrap;
  user-select: text;
}
</style>
