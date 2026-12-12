<script setup lang="ts">
// Box: a finished item: what it was, when it ran and how it went.
import type { QueueItem } from "@/api";
import { useQueueStore } from "@/stores/queue";
import { formatWhen } from "@/when";
import ItemLabel from "./ItemLabel.vue";
import ItemMeta from "./ItemMeta.vue";
import QueueCard from "./QueueCard.vue";

const props = defineProps<{ item: QueueItem }>();
const queue = useQueueStore();
</script>

<template>
  <QueueCard :item="props.item" class="done">
    <ItemLabel :item="props.item" />
    <ItemMeta
      >{{ queue.repoName(props.item.repo) }} · {{ props.item.finished ? formatWhen(props.item.finished) : "" }} ·
      {{ props.item.message }}</ItemMeta
    >
  </QueueCard>
</template>
