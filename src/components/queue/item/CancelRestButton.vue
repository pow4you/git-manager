<script setup lang="ts">
// Element: cancels a failed drip-feed step and the later ones waiting for it.
import type { QueueItem } from "@/api";
import { t } from "@/i18n";
import { useQueueStore } from "@/stores/queue";

const props = defineProps<{ item: QueueItem }>();
const queue = useQueueStore();
</script>

<template>
  <button
    v-if="queue.laterSteps(props.item)"
    :disabled="queue.busy === props.item.id"
    :title="t('queue.cancelRestTitle')"
    @click="queue.cancel(props.item.id, true)"
  >
    {{ t("queue.cancelRest") }}
  </button>
</template>
