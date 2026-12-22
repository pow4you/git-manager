<script setup lang="ts">
// Box: a failed item: what it is, when it was due, why it failed, what waits for it; Retry (runs it
// again now), Cancel, and Cancel the rest (it and the later drip-feed steps waiting for it).
import { RotateCwIcon, XIcon } from "@lucide/vue";
import type { QueueItem } from "@/gateway/queue";
import { t } from "@/i18n";
import { useQueueVM } from "@/viewmodels/queue";
import { formatWhen } from "@/format";
import Button from "@/components/ui/Button.vue";
import CancelButton from "./CancelButton.vue";
import ItemMeta from "./ItemMeta.vue";
import QueueCard from "./QueueCard.vue";

const props = defineProps<{ item: QueueItem }>();
const queue = useQueueVM();
</script>

<template>
  <QueueCard :item="props.item" class="border-danger">
    <ItemMeta>{{ t("queue.wasDue", { repo: queue.repoName(props.item.repo), when: formatWhen(props.item.due) }) }}</ItemMeta>
    <div class="mt-2 text-12 text-danger whitespace-pre-wrap select-text">{{ props.item.message }}</div>
    <ItemMeta v-if="queue.laterSteps(props.item)">{{ t("queue.laterWait", queue.laterSteps(props.item)) }}</ItemMeta>
    <template #actions>
      <Button :disabled="queue.busy === props.item.id" :title="t('queue.retryTitle')" @click="queue.runNow(props.item.id)">
        <RotateCwIcon :size="14" aria-hidden="true" />
        {{ t("queue.retry") }}
      </Button>
      <CancelButton :item="props.item" />
      <Button
        v-if="queue.laterSteps(props.item)"
        :disabled="queue.busy === props.item.id"
        :title="t('queue.cancelRestTitle')"
        @click="queue.cancel(props.item.id, true)"
      >
        <XIcon :size="14" aria-hidden="true" />
        {{ t("queue.cancelRest") }}
      </Button>
    </template>
  </QueueCard>
</template>
