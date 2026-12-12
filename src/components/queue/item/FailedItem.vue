<script setup lang="ts">
// Box: a failed item: what it is, when it was due, why it failed, what waits for it; Retry, Cancel
// and Cancel the rest.
import type { QueueItem } from "@/api";
import { t } from "@/i18n";
import { useQueueStore } from "@/stores/queue";
import { formatWhen } from "@/when";
import CancelButton from "./CancelButton.vue";
import CancelRestButton from "./CancelRestButton.vue";
import FailReason from "./FailReason.vue";
import ItemLabel from "./ItemLabel.vue";
import ItemMeta from "./ItemMeta.vue";
import QueueCard from "./QueueCard.vue";
import RetryButton from "./RetryButton.vue";

const props = defineProps<{ item: QueueItem }>();
const queue = useQueueStore();
</script>

<template>
  <QueueCard :item="props.item" class="failed">
    <ItemLabel :item="props.item" />
    <ItemMeta>{{ t("queue.wasDue", { repo: queue.repoName(props.item.repo), when: formatWhen(props.item.due) }) }}</ItemMeta>
    <FailReason :item="props.item" />
    <ItemMeta v-if="queue.laterSteps(props.item)">{{ t("queue.laterWait", queue.laterSteps(props.item)) }}</ItemMeta>
    <template #actions>
      <RetryButton :item="props.item" />
      <CancelButton :item="props.item" />
      <CancelRestButton :item="props.item" />
    </template>
  </QueueCard>
</template>
