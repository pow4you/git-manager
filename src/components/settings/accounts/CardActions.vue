<script setup lang="ts">
// Box: the buttons of an Accounts form, on the right.
</script>

<template>
  <div class="edit-actions"><slot /></div>
</template>

<style scoped>
.edit-actions {
  display: flex;
  justify-content: flex-end;
  gap: var(--s5);
}
</style>
