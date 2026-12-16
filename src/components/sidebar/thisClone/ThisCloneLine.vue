<script setup lang="ts">
// Element: one thing a clone lacks ("History since 2025-12-14") and the button that gets it.
defineProps<{ text: string; action: string; title?: string }>();
const emit = defineEmits<{ run: [] }>();
</script>

<template>
  <div class="line">
    <span class="text" :title="title || text">{{ text }}</span>
    <button type="button" class="quiet" @click="emit('run')">{{ action }}</button>
  </div>
</template>

<style scoped>
.line {
  display: flex;
  align-items: center;
  gap: var(--s5);
  min-height: var(--row-height);
  padding: 0 var(--s8) 0 var(--s13);
}

.text {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

button {
  flex: none;
  font-size: var(--fs-sm);
}
</style>
