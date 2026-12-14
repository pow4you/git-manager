<script setup lang="ts">
// Element: how far the clone is, overall and in the current phase.
import { useClone } from "./clone";

const c = useClone();
</script>

<template>
  <div v-if="c.progress" class="progress">
    <div class="bar"><div :style="{ width: `${c.progress.overall}%` }" /></div>
    <span class="muted small">{{ c.progress.phase }} {{ c.progress.percent ? `${c.progress.percent}%` : "" }}</span>
  </div>
</template>

<style scoped>
.progress {
  display: flex;
  flex-direction: column;
  gap: var(--s5);
}

.bar {
  height: 0.375rem;
  border-radius: 0.1875rem;
  background: var(--bg-hover);
  overflow: hidden;
}

.bar div {
  height: 100%;
  background: var(--accent);
  transition: width 0.2s;
}

.small {
  font-size: var(--fs-sm);
}
</style>
