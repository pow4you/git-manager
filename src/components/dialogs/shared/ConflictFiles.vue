<script setup lang="ts">
// Element: files expected to conflict, under a sentence that says what happens then. Used by every
// conflict check before acting (merge, pull, move, copy, revert, reshape).
import WarningNote from "./WarningNote.vue";

defineProps<{ message: string; files: string[] }>();
</script>

<template>
  <WarningNote class="my-8">
    <p>{{ message }}</p>
    <ul class="m-0 pl-21">
      <li v-for="f in files" :key="f" class="font-mono text-12">{{ f }}</li>
    </ul>
  </WarningNote>
</template>
