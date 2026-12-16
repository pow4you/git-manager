<script setup lang="ts">
// Element: a small hint under a field; red for a problem with what was entered.
defineProps<{ problem?: boolean }>();
</script>

<template>
  <span class="text-12" :class="problem ? 'text-danger' : 'text-muted'"><slot /></span>
</template>
