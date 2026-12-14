<script setup lang="ts">
// Element: how many branches a folded parent or folder holds.
defineProps<{ count: number }>();
</script>

<template>
  <span class="under muted">{{ count }}</span>
</template>

<style scoped>
.under {
  flex: none;
  font-size: var(--fs-sm);
}
</style>
