<script setup lang="ts">
// Box: the file previewed below the graph: an uncommitted file (editable, like in Changes) or a
// file of the selected commit.
import { useHistoryStore } from "@/stores/history";
import DiffView from "@/components/diff/DiffView.vue";

const history = useHistoryStore();
</script>

<template>
  <DiffView v-if="history.workTreeFile" class="preview" :file="history.workTreeFile" closable />
  <DiffView v-else-if="history.preview" class="preview" :commit="history.preview" closable />
</template>

<style scoped>
.preview {
  animation: gm-fade-up var(--dur) var(--ease-out);
}
</style>
