<script setup lang="ts">
// Box: one clone option: its name on the left, the choices (slot) on the right and, under them, a
// plain-language hint (slot `hint`).
defineProps<{ label: string }>();
</script>

<template>
  <div class="option" role="group" :aria-label="label">
    <span class="label muted">{{ label }}</span>
    <div class="choices"><slot /></div>
    <span v-if="$slots.hint" class="hint muted"><slot name="hint" /></span>
  </div>
</template>

<style scoped>
.option {
  display: grid;
  grid-template-columns: calc(var(--s34) + var(--s55)) 1fr;
  column-gap: var(--s13);
  row-gap: var(--s3);
  align-items: center;
}

.choices {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: var(--s5) var(--s13);
  min-height: var(--h-control);
}

.hint {
  grid-column: 2;
  font-size: var(--fs-sm);
}
</style>
