<script setup lang="ts">
// Element: a small "+" button, as in section headers. Clicks fall through to the caller.
import { PlusIcon } from "lucide-vue-next";

defineProps<{ title: string; label: string; disabled?: boolean }>();
</script>

<template>
  <button class="add quiet icon" :disabled="disabled" :title="title" :aria-label="label">
    <PlusIcon :size="13" aria-hidden="true" />
  </button>
</template>

<style scoped>
/* The app's .quiet .icon button, small and muted, for section headers. */
.add {
  width: 1.25rem;
  height: 1.25rem;
  margin-right: calc(var(--s5) * -1);
  color: var(--text-muted);
}

.add:hover:not(:disabled) {
  color: var(--accent);
}
</style>
