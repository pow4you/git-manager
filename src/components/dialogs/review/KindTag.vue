<script setup lang="ts">
// Element: a small rounded tag on a card; its text comes in the slot.
</script>

<template>
  <span class="kind"><slot /></span>
</template>

<style scoped>
.kind {
  flex: none;
  padding: 0 var(--s5);
  font-size: var(--fs-xs);
  line-height: 0.9375rem;
  border-radius: 0.5rem;
  background: var(--bg-subtle);
  border: 0.0625rem solid var(--border);
  color: var(--text-muted);
}
</style>
