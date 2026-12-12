<script setup lang="ts">
// Element: runs a scheduled item now instead of at its time; waits for an earlier drip-feed step.
import type { QueueItem } from "@/api";
import { t } from "@/i18n";
import { useQueueStore } from "@/stores/queue";

const props = defineProps<{ item: QueueItem }>();
const queue = useQueueStore();
</script>

<template>
  <button
    :disabled="queue.busy === props.item.id || props.item.state === 'running' || !!queue.heldBy(props.item)"
    :title="
      queue.heldBy(props.item)
        ? t('queue.runsFirst', { step: queue.heldBy(props.item)!.step ?? '' })
        : t('queue.runNowTitle')
    "
    @click="queue.runNow(props.item.id)"
  >
    {{ t("queue.runNow") }}
  </button>
</template>
