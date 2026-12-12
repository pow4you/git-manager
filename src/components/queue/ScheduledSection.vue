<script setup lang="ts">
// Box: items waiting for their time, or running now.
import { t } from "@/i18n";
import { useQueueStore } from "@/stores/queue";
import ScheduledItem from "./item/ScheduledItem.vue";
import SectionHead from "./SectionHead.vue";

const queue = useQueueStore();
</script>

<template>
  <section v-if="queue.waiting.length">
    <SectionHead>{{ t("queue.scheduled") }}</SectionHead>
    <ScheduledItem v-for="i in queue.waiting" :key="i.id" :item="i" />
  </section>
</template>
