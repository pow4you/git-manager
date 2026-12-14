<script setup lang="ts">
// Element: the name of a row; takes the free width and is cut with an ellipsis when it does not
// fit.
</script>

<template>
  <span class="name"><slot /></span>
</template>

<style scoped>
.name {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
</style>
