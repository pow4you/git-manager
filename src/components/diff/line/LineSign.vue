<script setup lang="ts">
// Element: + for an added line, - for a removed one, blank for context.
defineProps<{ kind: string }>();
</script>

<template>
  <span class="sign">{{ kind === " " ? "" : kind }}</span>
</template>

<style scoped>
.sign {
  color: var(--text-muted);
  user-select: none;
}
</style>
