<script setup lang="ts">
// Box: a section title, with its buttons (the slot) on the right.
defineProps<{ title: string }>();
</script>

<template>
  <h3 :class="{ 'with-action': $slots.default }">
    {{ title }}
    <slot />
  </h3>
</template>

<style scoped>
h3 {
  margin: 0.625rem 0.875rem 0.25rem;
  font-size: 0.6875rem;
  font-weight: 600;
  text-transform: uppercase;
  letter-spacing: 0.04em;
  color: var(--text-muted);
}

.with-action {
  display: flex;
  align-items: center;
  justify-content: space-between;
}
</style>
