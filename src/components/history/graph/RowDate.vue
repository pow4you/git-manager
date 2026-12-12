<script setup lang="ts">
// Element: the date column of a graph row, relative ("2 days ago").
import { relativeTime } from "@/api";

defineProps<{ time: number }>();
</script>

<template>
  <div class="date muted">{{ relativeTime(time) }}</div>
</template>

<style scoped>
.date {
  flex: none;
  width: 6.25rem;
  text-align: right;
  white-space: nowrap;
}
</style>
