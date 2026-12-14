<script setup lang="ts">
// Element: a small hint under a field; red for a problem with what was entered.
defineProps<{ problem?: boolean }>();
</script>

<template>
  <span :class="problem ? 'problem' : 'hint muted'"><slot /></span>
</template>

<style scoped>
.hint {
  font-size: var(--fs-sm);
}

.problem {
  font-size: var(--fs-sm);
  color: var(--danger);
}
</style>
