<script setup lang="ts">
// Element: when queued items run: while the app is open, and through Windows Task Scheduler
// while it is closed (or why that could not be set up).
import { computed } from "vue";
import { t } from "@/i18n";
import { useQueueStore } from "@/stores/queue";

const queue = useQueueStore();

const text = computed(() => {
  const s = queue.state?.scheduler;
  if (!s) return "";
  if (!s.supported) return t("queue.scheduler.unsupported");
  if (s.error) return t("queue.scheduler.error", { error: s.error });
  return s.active ? t("queue.scheduler.active") : t("queue.scheduler.inactive");
});
</script>

<template>
  <p class="muted">{{ text }}</p>
</template>

<style scoped>
p {
  margin: 0;
  max-width: 80ch;
}
</style>
