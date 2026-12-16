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
  padding: 0 var(--s5);
  font-size: var(--fs-xs);
  font-weight: 400;
}
</style>
