<script setup lang="ts">
// Element: the commit message after its first line; nothing when there is none.
import { computed } from "vue";

const props = defineProps<{ message: string }>();
const body = computed(() => props.message.split("\n").slice(1).join("\n").trim());
</script>

<template>
  <pre v-if="body" class="body">{{ body }}</pre>
</template>

<style scoped>
.body {
  margin: 0 0 var(--s8);
  font: inherit;
  white-space: pre-wrap;
  color: var(--text-muted);
  max-height: 10rem;
  overflow: auto;
}
</style>
