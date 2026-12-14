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
  margin: var(--s8) var(--s13) var(--s5);
  font-size: var(--fs-xs);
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
