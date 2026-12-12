<script setup lang="ts">
// Box: the view's title and what runs queued items.
import { t } from "@/i18n";
import SchedulerNote from "./SchedulerNote.vue";
</script>

<template>
  <header>
    <h2>{{ t("queue.title") }}</h2>
    <SchedulerNote />
  </header>
</template>

<style scoped>
header {
  padding: 0.875rem 1.25rem 0.625rem;
  border-bottom: 0.0625rem solid var(--border);
}

h2 {
  margin: 0 0 0.25rem;
  font-size: 1rem;
}
</style>
