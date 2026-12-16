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
  gap: var(--s8);
  align-items: flex-start;
  padding: var(--s8) var(--s8);
  margin-bottom: var(--s5);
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
  margin-top: var(--s2);
}

.main {
  flex: 1;
  min-width: 0;
}

.actions {
  display: flex;
  gap: var(--s5);
  flex: none;
}
</style>
