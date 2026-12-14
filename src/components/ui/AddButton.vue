<script setup lang="ts">
// Element: a small "+" button, as in section headers. Clicks fall through to the caller.
import { PlusIcon } from "lucide-vue-next";

defineProps<{ title: string; label: string; disabled?: boolean }>();
</script>

<template>
  <button class="add" :disabled="disabled" :title="title" :aria-label="label">
    <PlusIcon :size="13" aria-hidden="true" />
  </button>
</template>

<style scoped>
.add {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 1.25rem;
  height: 1.25rem;
  margin-right: calc(var(--s5) * -1);
  padding: 0;
  border-color: transparent;
  background: transparent;
  color: var(--text-muted);
}

.add:hover:not(:disabled) {
  color: var(--accent);
  background: var(--bg-hover);
}
</style>
