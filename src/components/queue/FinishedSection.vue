<script setup lang="ts">
// Box: items that ran, with Clear.
import { t } from "@/i18n";
import { useQueueStore } from "@/stores/queue";
import ClearFinishedButton from "./item/ClearFinishedButton.vue";
import FinishedItem from "./item/FinishedItem.vue";
import SectionHead from "./SectionHead.vue";

const queue = useQueueStore();
</script>

<template>
  <section v-if="queue.done.length">
    <SectionHead>
      {{ t("queue.finished") }}
      <ClearFinishedButton />
    </SectionHead>
    <FinishedItem v-for="i in queue.done" :key="i.id" :item="i" />
  </section>
</template>
