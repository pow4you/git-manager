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
  margin: 0 0 var(--s5);
  font-size: var(--fs-lg);
  line-height: 1.25;
  font-weight: 600;
}
</style>
