<script setup lang="ts">
// Element: a small hint under a field; red for a problem with what was entered.
defineProps<{ problem?: boolean }>();
</script>

<template>
  <span :class="problem ? 'problem' : 'hint muted'"><slot /></span>
</template>

<style scoped>
.hint {
  font-size: 0.75rem;
}

.problem {
  font-size: 0.75rem;
  color: var(--danger);
}
</style>
