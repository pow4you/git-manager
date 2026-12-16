<script setup lang="ts">
// Element: what the last profile action did, or why it failed.
import { useProfilesStore } from "@/stores/profiles";

const profiles = useProfilesStore();
</script>

<template>
  <p v-if="profiles.info" class="info">{{ profiles.info }}</p>
  <p v-if="profiles.error" class="error">{{ profiles.error }}</p>
</template>

<style scoped>
.info,
.error {
  margin: 0;
  padding: 0 0 var(--s8);
  white-space: pre-wrap;
  user-select: text;
}

.error {
  color: var(--danger);
}
</style>
