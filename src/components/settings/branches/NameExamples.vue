<script setup lang="ts">
// Element: each example message with the branch name it gets.
import { nameExamples, useSettingsFormStore } from "@/stores/settingsForm";

const form = useSettingsFormStore();
const messages = nameExamples();
</script>

<template>
  <ul class="examples">
    <li v-for="(n, i) in form.previewNames" :key="i">
      <span class="muted">{{ messages[i] }}</span> <span class="mono">{{ n }}</span>
    </li>
  </ul>
</template>

<style scoped>
.examples {
  margin: 0;
  padding: 0;
  list-style: none;
  display: grid;
  gap: var(--s2);
}

li {
  display: flex;
  gap: var(--s8);
  flex-wrap: wrap;
}
</style>
