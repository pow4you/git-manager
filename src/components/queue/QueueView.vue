<script setup lang="ts">
// Box: the Queue view: what runs it, then the items that need attention, are scheduled, or are
// finished.
import { t } from "@/i18n";
import { useQueueStore } from "@/stores/queue";
import FailedSection from "./FailedSection.vue";
import FinishedSection from "./FinishedSection.vue";
import QueueHeader from "./QueueHeader.vue";
import ScheduledSection from "./ScheduledSection.vue";

const queue = useQueueStore();
</script>

<template>
  <div class="queue">
    <QueueHeader />
    <div class="scroll">
      <p v-if="!queue.items.length" class="empty muted">{{ t("queue.empty") }}</p>
      <FailedSection />
      <ScheduledSection />
      <FinishedSection />
    </div>
  </div>
</template>

<style scoped>
.queue {
  display: flex;
  flex-direction: column;
  min-height: 0;
  min-width: 0;
}

.scroll {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
  padding: var(--s8) var(--s21) var(--s21);
}

.empty {
  padding: var(--s21) 0;
}
</style>
