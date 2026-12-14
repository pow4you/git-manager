<script setup lang="ts">
// Element: why no lines are shown: loading, too large, binary, not text, or no content change.
import { useDiff } from "@/composables/useDiff";

const diff = useDiff();
</script>

<template>
  <p v-if="diff.emptyMessage" class="notice muted">{{ diff.emptyMessage }}</p>
</template>

<style scoped>
.notice {
  margin: var(--s13) var(--s13);
}
</style>
