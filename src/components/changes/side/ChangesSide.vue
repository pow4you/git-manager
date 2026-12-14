<script setup lang="ts">
// Box: the left column of Changes: the file list with its head, and the commit form.
import { t } from "@/i18n";
import { useRepoStore } from "@/stores/repo";
import CommitForm from "../commit/CommitForm.vue";
import ChangesFiles from "./ChangesFiles.vue";
import ChangesListHead from "./ChangesListHead.vue";

const repo = useRepoStore();
</script>

<template>
  <div class="left">
    <ChangesListHead />
    <ChangesFiles class="files" />
    <div v-if="!repo.files.length" class="clean muted">{{ t("changes.clean") }}</div>
    <CommitForm />
  </div>
</template>

<style scoped>
.left {
  display: flex;
  flex-direction: column;
  min-height: 0;
  border-right: 0.0625rem solid var(--border);
}

.files {
  flex: 1;
  min-height: 0;
}

.clean {
  flex: 1;
  padding: var(--s13) var(--s13);
}
</style>
