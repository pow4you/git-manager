<script setup lang="ts">
// Box: items that failed and wait for Retry or Cancel.
import { t } from "@/i18n";
import { useQueueStore } from "@/stores/queue";
import FailedItem from "./item/FailedItem.vue";
import SectionHead from "./SectionHead.vue";

const queue = useQueueStore();
</script>

<template>
  <section v-if="queue.failed.length">
    <SectionHead>{{ t("queue.needsAttention") }}</SectionHead>
    <FailedItem v-for="i in queue.failed" :key="i.id" :item="i" />
  </section>
</template>
