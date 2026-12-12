<script setup lang="ts">
// Element: the first line of a commit message, as a heading.
import { computed } from "vue";

const props = defineProps<{ message: string }>();
const subject = computed(() => props.message.split("\n")[0]);
</script>

<template>
  <h2>{{ subject }}</h2>
</template>

<style scoped>
h2 {
  margin: 0 0 0.375rem;
  font-size: 0.875rem;
  font-weight: 600;
}
</style>
