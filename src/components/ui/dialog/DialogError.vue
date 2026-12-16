<script setup lang="ts">
// Element: what went wrong in a dialog, above its buttons.
defineProps<{ error?: string | null }>();
</script>

<template>
  <p v-if="error" class="m-0 pt-0 px-21 pb-8 text-danger whitespace-pre-wrap select-text">{{ error }}</p>
</template>
