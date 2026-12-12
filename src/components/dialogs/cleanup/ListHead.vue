<script setup lang="ts">
// Box: the small heading over a list, with links after it (slot).
defineProps<{ title: string }>();
</script>

<template>
  <h3>
    {{ title }}
    <slot />
  </h3>
</template>

<style scoped>
h3 {
  display: flex;
  align-items: baseline;
  gap: 0.5rem;
  margin: 0.875rem 0 0.25rem;
  font-size: 0.75rem;
  font-weight: 600;
}

h3 :slotted(.link) {
  font-size: 0.75rem;
  font-weight: normal;
}
</style>
