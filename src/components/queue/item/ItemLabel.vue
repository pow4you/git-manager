<script setup lang="ts">
// Element: what the item does, e.g. "Push feature to origin".
import type { QueueItem } from "@/api";

defineProps<{ item: QueueItem }>();
</script>

<template>
  <div class="label">{{ item.label }}</div>
</template>

<style scoped>
.label {
  overflow-wrap: anywhere;
}
</style>
