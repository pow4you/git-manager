<script setup lang="ts">
// Box: a heading inside a sidebar section (a role under a branch layout, a remote), with its
// buttons (the slot) on the right.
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
  margin: var(--s5) var(--s13) var(--s3) var(--s21);
  font-size: var(--fs-xs);
  font-weight: 600;
  color: var(--text-muted);
}

.with-action {
  display: flex;
  align-items: center;
  justify-content: space-between;
}
</style>
