<script setup lang="ts">
// Element: files expected to conflict, under a sentence that says what happens then. Used by every
// conflict check before acting (merge, pull, move, copy, revert, reshape).
import WarningNote from "./WarningNote.vue";

defineProps<{ message: string; files: string[] }>();
</script>

<template>
  <WarningNote class="conflicts">
    <p>{{ message }}</p>
    <ul>
      <li v-for="f in files" :key="f" class="mono">{{ f }}</li>
    </ul>
  </WarningNote>
</template>

<style scoped>
.conflicts {
  margin: var(--s8) 0;
}

ul {
  margin: 0;
  padding-left: var(--s21);
}
</style>
