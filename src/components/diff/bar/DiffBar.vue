<script setup lang="ts">
// Box: above the diff: the path, conflict and merge tags, Open in the IDE, and Close for a preview.
import ClosePreviewButton from "./ClosePreviewButton.vue";
import ConflictTag from "./ConflictTag.vue";
import DiffPath from "./DiffPath.vue";
import MergeTag from "./MergeTag.vue";
import OpenFileButton from "./OpenFileButton.vue";
</script>

<template>
  <header class="bar">
    <DiffPath class="grow" />
    <ConflictTag />
    <MergeTag />
    <OpenFileButton />
    <ClosePreviewButton />
  </header>
</template>

<style scoped>
.bar {
  display: flex;
  align-items: center;
  gap: var(--s8);
  padding: var(--s5) var(--s13);
  border-bottom: 0.0625rem solid var(--border);
}

.grow {
  flex: 1;
  min-width: 0;
}
</style>
