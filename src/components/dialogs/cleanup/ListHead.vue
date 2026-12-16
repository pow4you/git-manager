<script setup lang="ts">
// Box: the small heading over a list, with links after it (slot; give them `text-12 font-normal`).
defineProps<{ title: string }>();
</script>

<template>
  <h3 class="flex items-baseline gap-8 mt-13 mx-0 mb-5 text-12 font-semibold">
    {{ title }}
    <slot />
  </h3>
</template>
