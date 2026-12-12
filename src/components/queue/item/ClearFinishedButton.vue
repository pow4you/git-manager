<script setup lang="ts">
// Element: removes the finished items.
import { t } from "@/i18n";
import { useQueueStore } from "@/stores/queue";

const queue = useQueueStore();
</script>

<template>
  <button class="mini" :disabled="!!queue.busy" @click="queue.clearFinished">{{ t("queue.clear") }}</button>
</template>

<style scoped>
.mini {
  padding: 0 0.375rem;
  font-size: 0.6875rem;
  font-weight: 400;
}
</style>
