<script setup lang="ts">
// Box: a finished item: what it was, when it ran and how it went.
import type { QueueItem } from "@/gateway/queue";
import { useQueueVM } from "@/viewmodels/queue";
import { formatWhen } from "@/format";
import ItemMeta from "./ItemMeta.vue";
import QueueCard from "./QueueCard.vue";

const props = defineProps<{ item: QueueItem }>();
const queue = useQueueVM();
</script>

<template>
  <QueueCard :item="props.item" class="bg-bg-subtle">
    <ItemMeta
      >{{ queue.repoName(props.item.repo) }} · {{ props.item.finished ? formatWhen(props.item.finished) : "" }} ·
      {{ props.item.message }}</ItemMeta
    >
  </QueueCard>
</template>
