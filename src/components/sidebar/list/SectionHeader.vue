<script setup lang="ts">
// Box: a heading inside a sidebar section (a role under a branch layout, a remote), with its
// buttons (the slot) on the right.
defineProps<{ title: string }>();
</script>

<template>
  <h3 class="mt-5 mr-13 mb-3 ml-21 text-10 font-semibold text-muted" :class="{ 'flex items-center justify-between': $slots.default }">
    {{ title }}
    <slot />
  </h3>
</template>
