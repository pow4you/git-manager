<script setup lang="ts">
// Element: a small muted number beside a name: how many things a folder, group or folded parent
// holds.
defineProps<{ count: number }>();
</script>

<template>
  <span class="shrink-0 text-10 font-normal text-muted tabular-nums">{{ count }}</span>
</template>
