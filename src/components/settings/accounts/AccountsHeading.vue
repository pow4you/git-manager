<script setup lang="ts">
// Element: the heading of a part of Accounts, with a line that says what it is for.
defineProps<{ title: string; text: string }>();
</script>

<template>
  <h3 class="mt-0 mx-0 mb-2 text-16">{{ title }}</h3>
  <p class="mt-0 mx-0 mb-8 text-muted">{{ text }}</p>
</template>
