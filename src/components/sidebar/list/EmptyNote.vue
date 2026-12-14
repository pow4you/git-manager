<script setup lang="ts">
// Element: the line shown in a section with nothing in it.
</script>

<template>
  <div class="none muted"><slot /></div>
</template>

<style scoped>
.none {
  padding: var(--s3) var(--s21);
}
</style>
