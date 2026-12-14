<script setup lang="ts">
// Element: why GitHub could not be read, cut to three lines; the tooltip has all of it.
import { useGithubStore } from "@/stores/github";

const github = useGithubStore();
</script>

<template>
  <p v-if="github.status?.error" class="gh-error" :title="github.status.error">{{ github.status.error }}</p>
</template>

<style scoped>
.gh-error {
  margin: 0 0 var(--s8);
  font-size: var(--fs-xs);
  color: var(--text-muted);
  display: -webkit-box;
  -webkit-line-clamp: 3;
  -webkit-box-orient: vertical;
  overflow: hidden;
}
</style>
