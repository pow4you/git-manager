<script setup lang="ts">
// Element: a small number or date field inside a line of text and choices ("Last [50] commits").
const value = defineModel<string | number>({ required: true });
defineProps<{ type: "number" | "date"; min?: number; disabled?: boolean }>();
</script>

<template>
  <input v-if="type === 'number'" v-model.number="value" type="number" :min="min" :disabled="disabled" class="inline num" />
  <input v-else v-model="value" type="date" :disabled="disabled" class="inline" />
</template>

<style scoped>
.inline {
  font: inherit;
  color: inherit;
  background: var(--bg);
  border: 0.0625rem solid var(--border);
  border-radius: var(--radius);
  padding: var(--s2) var(--s5);
}

.num {
  width: var(--s55);
}
</style>
