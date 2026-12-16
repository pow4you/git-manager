<script setup lang="ts">
// Element: a small counter on the top-right corner of a tab or button; takes no width.
defineProps<{ count: number }>();
</script>

<template>
  <!-- Its weight is fixed so it does not change when the tab around it turns bold. -->
  <span
    class="absolute -top-[0.4375rem] -right-[0.25rem] flex justify-center min-w-[1rem] px-5 rounded-[0.4375rem] text-10 font-semibold leading-[0.875rem] bg-accent text-accent-contrast"
  >{{ count }}</span>
</template>
