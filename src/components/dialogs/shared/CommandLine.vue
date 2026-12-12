<script setup lang="ts">
// Element: the git command an action runs, shown small under it.
</script>

<template>
  <p class="command"><slot /></p>
</template>

<style scoped>
.command {
  margin: 0.5rem 0 0;
  font-family: var(--mono);
  font-size: 0.75rem;
  color: var(--text-muted);
  overflow-wrap: anywhere;
}
</style>
