<script setup lang="ts">
// Element: a heading inside a Settings section.
</script>

<template>
  <h3><slot /></h3>
</template>

<style scoped>
h3 {
  margin: var(--s13) 0 var(--s5);
  font-size: var(--fs);
}
</style>
