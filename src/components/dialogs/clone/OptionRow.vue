<script setup lang="ts">
// Box: one clone option: its name on the left, the choices (slot) on the right and, under them, a
// plain-language hint (slot `hint`).
defineProps<{ label: string }>();
</script>

<template>
  <div class="grid grid-cols-[calc(var(--s34)+var(--s55))_1fr] gap-x-13 gap-y-3 items-center" role="group" :aria-label="label">
    <span class="text-muted">{{ label }}</span>
    <div class="flex flex-wrap items-center gap-y-5 gap-x-13 min-h-control"><slot /></div>
    <span v-if="$slots.hint" class="col-start-2 text-12 text-muted"><slot name="hint" /></span>
  </div>
</template>
