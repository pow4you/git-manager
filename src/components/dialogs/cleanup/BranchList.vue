<script setup lang="ts">
// Box: a bordered list of branches; its rows come in the slot.
</script>

<template>
  <ul class="list"><slot /></ul>
</template>

<style scoped>
.list {
  list-style: none;
  margin: 0;
  padding: 0;
  border: 0.0625rem solid var(--border);
  border-radius: var(--radius);
}

.list :slotted(li) {
  display: flex;
  align-items: center;
  gap: 0.5rem;
  padding: 0.3125rem 0.625rem;
  cursor: default;
}

.list :slotted(li + li) {
  border-top: 0.0625rem solid var(--border);
}

.list :slotted(li:hover) {
  background: var(--bg-hover);
}
</style>
