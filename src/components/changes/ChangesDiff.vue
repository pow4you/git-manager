<script setup lang="ts">
// Box: the diff of the file selected in Changes, where lines and blocks can be staged; or a note
// while there is nothing to commit.
import { t } from "@/i18n";
import { useChangesStore } from "@/stores/changes";
import DiffView from "@/components/diff/DiffView.vue";

const changes = useChangesStore();
</script>

<template>
  <DiffView v-if="changes.selectedFile" :file="changes.selectedFile" />
  <div v-else class="nothing muted">{{ t("changes.nothing") }}</div>
</template>

<style scoped>
.nothing {
  display: grid;
  place-items: center;
  padding: var(--s21);
}
</style>
