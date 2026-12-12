<script setup lang="ts">
// Box: a bordered form of Accounts; its fields and buttons come in the slot.
</script>

<template>
  <form class="edit"><slot /></form>
</template>

<style scoped>
.edit {
  display: flex;
  flex-direction: column;
  gap: 0.375rem;
  padding: 0.25rem 0.75rem 0.75rem;
  border: 0.0625rem solid var(--border);
  border-radius: var(--radius);
}

.edit :slotted(p) {
  margin: 0;
}
</style>
