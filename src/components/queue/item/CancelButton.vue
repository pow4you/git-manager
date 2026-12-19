<script setup lang="ts">
// Element: takes an item out of the queue. Not while it runs.
import { XIcon } from "@lucide/vue";
import type { QueueItem } from "@/api";
import { t } from "@/i18n";
import { useQueueStore } from "@/stores/queue";
import Button from "@/components/ui/Button.vue";

const props = defineProps<{ item: QueueItem }>();
const queue = useQueueStore();
</script>

<template>
  <Button :disabled="queue.busy === props.item.id || props.item.state === 'running'" @click="queue.cancel(props.item.id)">
    <XIcon :size="14" aria-hidden="true" />
    {{ t("queue.cancel") }}
  </Button>
</template>
