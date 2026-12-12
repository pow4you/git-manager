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
  gap: 0.125rem;
}

li {
  display: flex;
  gap: 0.5rem;
  flex-wrap: wrap;
}
</style>
