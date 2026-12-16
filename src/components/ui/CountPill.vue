<script setup lang="ts">
// Element: a small counter on the top-right corner of a tab or button; takes no width.
defineProps<{ count: number }>();
</script>

<template>
  <span class="count-pill">{{ count }}</span>
</template>

<style scoped>
/* Its weight is fixed so it does not change when the tab around it turns bold. */
.count-pill {
  position: absolute;
  top: -0.4375rem;
  right: -0.25rem;
  display: flex;
  justify-content: center;
  min-width: 1rem;
  padding: 0 var(--s5);
  font-weight: 600;
  border-radius: 0.4375rem;
  font-size: var(--fs-xs);
  line-height: 0.875rem;
  background: var(--accent);
  color: var(--accent-contrast);
}
</style>
