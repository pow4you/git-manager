<script setup lang="ts">
// Element: a hint under a setting's control (in a SettingRow); red when the value is not valid.
defineProps<{ error?: boolean }>();
</script>

<template>
  <span class="col-start-2 text-12" :class="error ? 'text-danger' : 'text-muted'"><slot /></span>
</template>
