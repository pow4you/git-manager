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
  gap: var(--s8);
  margin: var(--s13) 0 var(--s5);
  font-size: var(--fs-sm);
  font-weight: 600;
}

h3 :slotted(.link) {
  font-size: var(--fs-sm);
  font-weight: normal;
}
</style>
