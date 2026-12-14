<script setup lang="ts">
// Box: the last error, until dismissed.
import { useNoticesStore } from "@/stores/notices";
import DismissButton from "@/components/ui/DismissButton.vue";

const notices = useNoticesStore();
</script>

<template>
  <div v-if="notices.error" class="error-bar">
    <span>{{ notices.error }}</span>
    <DismissButton @click="notices.clearError" />
  </div>
</template>

<style scoped>
.error-bar {
  display: flex;
  justify-content: space-between;
  gap: var(--s13);
  padding: var(--s5) var(--s13);
  color: var(--danger);
  border-bottom: 0.0625rem solid var(--border);
  white-space: pre-wrap;
  user-select: text;
}
</style>
