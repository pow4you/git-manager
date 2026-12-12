<script setup lang="ts">
// Element: a commit or a push.
import { GitCommitHorizontalIcon, UploadIcon } from "lucide-vue-next";
import type { QueueItem } from "@/api";

defineProps<{ item: QueueItem }>();
</script>

<template>
  <component :is="item.action.type === 'Commit' ? GitCommitHorizontalIcon : UploadIcon" :size="16" class="kind" />
</template>

<style scoped>
.kind {
  flex: none;
  color: var(--text-muted);
}
</style>
