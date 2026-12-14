<script setup lang="ts">
// Element: the date column of a graph row: date and time in the locale's short form; how long
// ago as its tooltip.
import { relativeTime, shortDateTime } from "@/api";

defineProps<{ time: number }>();
</script>

<template>
  <div class="date muted" :title="relativeTime(time)">{{ shortDateTime(time) }}</div>
</template>

<style scoped>
.date {
  flex: none;
  width: var(--col-date);
  padding-left: var(--s8);
  text-align: right;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
</style>
