<script setup lang="ts">
// Element: on the first waiting step of a drip-feed, cancels every remaining step.
import type { QueueItem } from "@/api";
import { t } from "@/i18n";
import { useQueueStore } from "@/stores/queue";

const props = defineProps<{ item: QueueItem }>();
const queue = useQueueStore();
</script>

<template>
  <button
    v-if="queue.firstWaiting(props.item) && queue.laterSteps(props.item)"
    :disabled="queue.busy === props.item.id || props.item.state === 'running'"
    :title="t('queue.cancelAllTitle')"
    @click="queue.cancel(props.item.id, true)"
  >
    {{ t("queue.cancelAll", { n: queue.laterSteps(props.item) + 1 }) }}
  </button>
</template>
