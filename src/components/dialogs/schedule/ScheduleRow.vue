<script setup lang="ts">
// Box: one line of controls in the schedule dialog; a label when `label` is set.
defineProps<{ label?: boolean }>();
</script>

<template>
  <component :is="label ? 'label' : 'div'" class="flex items-center gap-8"><slot /></component>
</template>
