<script setup lang="ts">
// Element: a small staging box, ticked when on.
import { CheckIcon } from "lucide-vue-next";

defineProps<{ on: boolean }>();
</script>

<template>
  <span class="check" :class="{ on }"><CheckIcon v-if="on" :size="10" :stroke-width="3.5" /></span>
</template>

<style scoped>
.check {
  display: flex;
  align-items: center;
  justify-content: center;
  width: 0.75rem;
  height: 0.75rem;
  border: 0.09375rem solid var(--text-muted);
  border-radius: 0.1875rem;
  background: var(--bg);
  flex: none;
}

.check.on {
  background: var(--accent);
  border-color: var(--accent);
  color: var(--accent-contrast);
}
</style>
