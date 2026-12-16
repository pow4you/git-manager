<script setup lang="ts">
// Box: a radio or checkbox with its text, inside a line of controls.
</script>

<template>
  <label class="choice"><slot /></label>
</template>

<style scoped>
.choice {
  display: flex;
  align-items: center;
  gap: var(--s5);
}
</style>
