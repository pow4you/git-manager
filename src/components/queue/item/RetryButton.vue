<script setup lang="ts">
// Element: runs a failed item again now.
import type { QueueItem } from "@/api";
import { t } from "@/i18n";
import { useQueueStore } from "@/stores/queue";

const props = defineProps<{ item: QueueItem }>();
const queue = useQueueStore();
</script>

<template>
  <button :disabled="queue.busy === props.item.id" :title="t('queue.retryTitle')" @click="queue.runNow(props.item.id)">
    {{ t("queue.retry") }}
  </button>
</template>
