<script setup lang="ts">
// Box: a scheduled item: what it is and when it runs (or that it runs now); Run now (instead of at
// its time; waits for an earlier drip-feed step), Cancel, and on the first waiting step of a
// drip-feed Cancel all (every remaining step).
import { PlayIcon, XIcon } from "@lucide/vue";
import type { QueueItem } from "@/gateway/queue";
import { t } from "@/i18n";
import { useQueueVM } from "@/viewmodels/queue";
import Button from "@/components/ui/Button.vue";
import CancelButton from "./CancelButton.vue";
import DueTime from "./DueTime.vue";
import ItemMeta from "./ItemMeta.vue";
import QueueCard from "./QueueCard.vue";

const props = defineProps<{ item: QueueItem }>();
const queue = useQueueVM();
</script>

<template>
  <QueueCard :item="props.item" :class="{ 'border-accent': props.item.state === 'running' }">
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
      <Button
        :disabled="queue.busy === props.item.id || props.item.state === 'running' || !!queue.heldBy(props.item)"
        :title="
          queue.heldBy(props.item)
            ? t('queue.runsFirst', { step: queue.heldBy(props.item)!.step ?? '' })
            : t('queue.runNowTitle')
        "
        @click="queue.runNow(props.item.id)"
      >
        <PlayIcon :size="14" aria-hidden="true" />
        {{ t("queue.runNow") }}
      </Button>
      <CancelButton :item="props.item" />
      <Button
        v-if="queue.firstWaiting(props.item) && queue.laterSteps(props.item)"
        :disabled="queue.busy === props.item.id || props.item.state === 'running'"
        :title="t('queue.cancelAllTitle')"
        @click="queue.cancel(props.item.id, true)"
      >
        <XIcon :size="14" aria-hidden="true" />
        {{ t("queue.cancelAll", { n: queue.laterSteps(props.item) + 1 }) }}
      </Button>
    </template>
  </QueueCard>
</template>
