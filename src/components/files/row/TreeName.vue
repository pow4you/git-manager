<script setup lang="ts">
// Element: a row's name, cut with an ellipsis.
</script>

<template>
  <span class="name"><slot /></span>
</template>

<style scoped>
.name {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
</style>
