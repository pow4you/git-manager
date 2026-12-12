<script setup lang="ts">
// Box: the card of a queued item: what kind it is, what it is (slot), and its buttons (slot
// `actions`).
import type { QueueItem } from "@/api";
import KindIcon from "./KindIcon.vue";

defineProps<{ item: QueueItem }>();
</script>

<template>
  <article class="item">
    <KindIcon :item="item" class="kind" />
    <div class="main"><slot /></div>
    <div v-if="$slots.actions" class="actions"><slot name="actions" /></div>
  </article>
</template>

<style scoped>
.item {
  display: flex;
  gap: 0.625rem;
  align-items: flex-start;
  padding: 0.5rem 0.625rem;
  margin-bottom: 0.375rem;
  border: 0.0625rem solid var(--border);
  border-radius: var(--radius);
  background: var(--bg);
}

.item.failed {
  border-color: var(--danger);
}

.item.running {
  border-color: var(--accent);
}

.item.done {
  background: var(--bg-subtle);
}

.kind {
  margin-top: 0.125rem;
}

.main {
  flex: 1;
  min-width: 0;
}

.actions {
  display: flex;
  gap: 0.375rem;
  flex: none;
}
</style>
