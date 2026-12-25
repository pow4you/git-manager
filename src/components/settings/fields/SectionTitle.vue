<script setup lang="ts">
// Element: a Settings page's title, with a line under it when the page needs one.
defineProps<{ hint?: string }>();
</script>

<template>
  <h2 class="mt-5 mx-0 text-21" :class="hint ? 'mb-2' : 'mb-13'"><slot /></h2>
  <p v-if="hint" class="mt-0 mx-0 mb-21 text-muted">{{ hint }}</p>
</template>
