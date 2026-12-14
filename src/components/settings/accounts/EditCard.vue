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
  gap: var(--s5);
  padding: var(--s5) var(--s13) var(--s13);
  border: 0.0625rem solid var(--border);
  border-radius: var(--radius);
}

.edit :slotted(p) {
  margin: 0;
}
</style>
