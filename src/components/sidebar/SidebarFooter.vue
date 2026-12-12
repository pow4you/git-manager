<script setup lang="ts">
// Box: the bottom of the sidebar: a GitHub problem, if any, and Clean up branches.
import CleanupButton from "./CleanupButton.vue";
import GithubError from "./GithubError.vue";
</script>

<template>
  <div class="actions">
    <GithubError />
    <CleanupButton class="cleanup" />
  </div>
</template>

<style scoped>
.actions {
  padding: 0.625rem 0.875rem;
  border-top: 0.0625rem solid var(--border);
}

.cleanup {
  width: 100%;
}
</style>
