<script setup lang="ts">
// Box: a scheduled item: what it is and when it runs (or that it runs now); Run now, Cancel, and
// Cancel all on the first waiting step of a drip-feed.
import type { QueueItem } from "@/api";
import { t } from "@/i18n";
import { useQueueStore } from "@/stores/queue";
import CancelAllButton from "./CancelAllButton.vue";
import CancelButton from "./CancelButton.vue";
import DueTime from "./DueTime.vue";
import ItemLabel from "./ItemLabel.vue";
import ItemMeta from "./ItemMeta.vue";
import QueueCard from "./QueueCard.vue";
import RunNowButton from "./RunNowButton.vue";

const props = defineProps<{ item: QueueItem }>();
const queue = useQueueStore();
</script>

<template>
  <QueueCard :item="props.item" :class="{ running: props.item.state === 'running' }">
    <ItemLabel :item="props.item" />
    <ItemMeta>
      {{ queue.repoName(props.item.repo) }} ·
      <template v-if="props.item.state === 'running'">{{ t("queue.runningNow") }}</template>
      <template v-else>
        <DueTime :item="props.item" />
        <template v-if="queue.heldBy(props.item)?.state === 'failed'">
          · {{ t("queue.waitsFor", { step: queue.heldBy(props.item)!.step ?? "" }) }}</template
        >
      </template>
    </ItemMeta>
    <template #actions>
      <RunNowButton :item="props.item" />
      <CancelButton :item="props.item" />
      <CancelAllButton :item="props.item" />
    </template>
  </QueueCard>
</template>
